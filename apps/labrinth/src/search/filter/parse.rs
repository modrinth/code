use chumsky::{
    Parser,
    input::{Checkpoint, Cursor},
    inspector::Inspector,
    prelude::*,
};
use thiserror::Error;

use super::{
    FilterComparison, FilterCondition, FilterExpr, FilterField, FilterLiteral,
    FilterPredicate,
};

type Extra<'src> = extra::Full<Rich<'src, char>, ParenthesisDepth, ()>;

/// Open parenthesis count, rewound on backtracking so it always matches the
/// recursion depth of the parser itself.
#[derive(Default)]
struct ParenthesisDepth(usize);

impl<'src> Inspector<'src, &'src str> for ParenthesisDepth {
    type Checkpoint = usize;

    fn on_token(&mut self, _: &char) {}

    fn on_save<'parse>(
        &self,
        _: &Cursor<'src, 'parse, &'src str>,
    ) -> Self::Checkpoint {
        self.0
    }

    fn on_rewind<'parse>(
        &mut self,
        checkpoint: &Checkpoint<'src, 'parse, &'src str, Self::Checkpoint>,
    ) {
        self.0 = *checkpoint.inspector();
    }
}

#[derive(Debug, Error)]
#[error("invalid filter at byte {position}: {message}")]
pub struct FilterParseError {
    position: usize,
    message: String,
}

fn keyword<'src>(
    keyword: &'static str,
) -> Boxed<'src, 'src, &'src str, (), Extra<'src>> {
    let keyword =
        keyword
            .chars()
            .fold(empty().ignored().boxed(), |parser, character| {
                parser
                    .then_ignore(one_of([
                        character.to_ascii_lowercase(),
                        character.to_ascii_uppercase(),
                    ]))
                    .boxed()
            });
    let boundary = any()
        .filter(|character: &char| {
            !character.is_ascii_alphanumeric() && !"_.".contains(*character)
        })
        .rewind()
        .ignored()
        .or(end());

    keyword.then_ignore(boundary).boxed()
}

fn quoted_literal<'src>(
    quote: char,
) -> Boxed<'src, 'src, &'src str, FilterLiteral, Extra<'src>> {
    let escaped = just('\\').ignore_then(any());
    let character = escaped.or(any()
        .filter(move |character| *character != quote && *character != '\\'));

    character
        .repeated()
        .collect::<String>()
        .delimited_by(just(quote), just(quote))
        .map(FilterLiteral::String)
        .boxed()
}

fn literal_parser<'src>()
-> Boxed<'src, 'src, &'src str, FilterLiteral, Extra<'src>> {
    let quoted = choice((
        quoted_literal('\''),
        quoted_literal('"'),
        quoted_literal('`'),
    ));
    let bare = any()
        .filter(|character: &char| {
            !character.is_whitespace() && !",[]()".contains(*character)
        })
        .repeated()
        .at_least(1)
        .collect::<String>()
        .map(FilterLiteral::from_bare);

    quoted.or(bare).padded().boxed()
}

fn field_name_parser<'src>() -> Boxed<'src, 'src, &'src str, String, Extra<'src>>
{
    any()
        .filter(|character: &char| {
            character.is_ascii_alphabetic() || "_.".contains(*character)
        })
        .then(
            any()
                .filter(|character: &char| {
                    character.is_ascii_alphanumeric()
                        || "_.".contains(*character)
                })
                .repeated()
                .collect::<Vec<_>>(),
        )
        .map(|(first, rest)| {
            std::iter::once(first).chain(rest).collect::<String>()
        })
        .boxed()
}

fn parser<'src>() -> impl Parser<'src, &'src str, FilterExpr, Extra<'src>> {
    let field_name = field_name_parser();
    let field = choice((
        field_name.clone(),
        field_name.clone().delimited_by(just('"'), just('"')),
        field_name.clone().delimited_by(just('\''), just('\'')),
        field_name.delimited_by(just('`'), just('`')),
    ))
    .map(FilterField::new)
    .padded();

    let literal = literal_parser();
    let list = literal
        .clone()
        .separated_by(just(',').padded())
        .at_least(1)
        .allow_trailing()
        .collect::<Vec<_>>()
        .delimited_by(just('[').padded(), just(']').padded());

    let comparison = choice((
        just("!=").to(FilterComparison::NotEqual),
        just(">=").to(FilterComparison::GreaterThanOrEqual),
        just("<=").to(FilterComparison::LessThanOrEqual),
        just('>').to(FilterComparison::GreaterThan),
        just('<').to(FilterComparison::LessThan),
        just('=').to(FilterComparison::Equal),
    ))
    .padded()
    .then(literal.clone())
    .map(|(comparison, value)| FilterCondition::Compare { comparison, value });

    let not_in = keyword("NOT")
        .padded()
        .ignore_then(keyword("IN"))
        .padded()
        .ignore_then(list.clone())
        .map(|values| FilterCondition::In {
            values,
            negated: true,
        });
    let in_list = keyword("IN").padded().ignore_then(list).map(|values| {
        FilterCondition::In {
            values,
            negated: false,
        }
    });
    let not_exists = keyword("NOT")
        .padded()
        .ignore_then(keyword("EXISTS"))
        .map(|()| FilterCondition::Exists { negated: true });
    let exists =
        keyword("EXISTS").map(|()| FilterCondition::Exists { negated: false });

    let predicate = field
        .then(choice((not_in, in_list, not_exists, exists, comparison)))
        .map(|(field, condition)| {
            FilterExpr::Predicate(FilterPredicate { field, condition })
        });

    let open_parenthesis = just('(').padded().try_map_with(|_, extra| {
        let depth: &mut ParenthesisDepth = extra.state();
        depth.0 += 1;
        if depth.0 > MAX_EXPRESSION_DEPTH {
            return Err(Rich::custom(
                extra.span(),
                "filter is nested too deeply",
            ));
        }
        Ok(())
    });
    // try_map_with, unlike map_with, also runs when the output is ignored
    let close_parenthesis = just(')').padded().try_map_with(|_, extra| {
        let depth: &mut ParenthesisDepth = extra.state();
        depth.0 -= 1;
        Ok(())
    });

    recursive(|expression| {
        let atom = predicate
            .clone()
            .or(expression.delimited_by(open_parenthesis, close_parenthesis))
            .padded();
        let unary = keyword("NOT")
            .padded()
            .repeated()
            .collect::<Vec<_>>()
            .then(atom)
            .try_map(|(operators, expression), span| {
                if operators.len() + depth(&expression) > MAX_EXPRESSION_DEPTH {
                    return Err(Rich::custom(
                        span,
                        "filter is nested too deeply",
                    ));
                }
                Ok(operators.into_iter().fold(expression, |expression, ()| {
                    FilterExpr::Not(Box::new(expression))
                }))
            });
        let and = unary
            .clone()
            .then(
                keyword("AND")
                    .padded()
                    .ignore_then(unary)
                    .repeated()
                    .collect::<Vec<_>>(),
            )
            .map(|(first, rest)| {
                FilterExpr::and(std::iter::once(first).chain(rest))
                    .expect("an expression always contains one operand")
            });

        and.clone()
            .then(
                keyword("OR")
                    .padded()
                    .ignore_then(and)
                    .repeated()
                    .collect::<Vec<_>>(),
            )
            .map(|(first, rest)| {
                FilterExpr::or(std::iter::once(first).chain(rest))
                    .expect("an expression always contains one operand")
            })
    })
    .padded()
    .then_ignore(end())
}

/// Parentheses are counted as the parser descends, so its own recursion stays
/// bounded. Every subexpression also passes through the unary check before it
/// can be nested further, so the walk in `depth` is bounded and later recursive
/// passes (normalize, drop) cannot overflow the stack.
const MAX_EXPRESSION_DEPTH: usize = 128;

fn depth(expression: &FilterExpr) -> usize {
    match expression {
        FilterExpr::Predicate(_) => 1,
        FilterExpr::Not(expression) => depth(expression) + 1,
        FilterExpr::And(expressions) | FilterExpr::Or(expressions) => {
            expressions.iter().map(depth).max().unwrap_or(0) + 1
        }
    }
}

pub fn parse_expression(input: &str) -> Result<FilterExpr, FilterParseError> {
    let mut depth = ParenthesisDepth::default();
    parser()
        .parse_with_state(input, &mut depth)
        .into_result()
        .map_err(|errors| {
            let error = errors.into_iter().next().unwrap_or_else(|| {
                Rich::custom((0..0).into(), "invalid filter")
            });
            let start = error.span().start;
            FilterParseError {
                position: start,
                message: error.to_string(),
            }
        })
}

#[cfg(test)]
mod tests {
    use super::parse_expression;
    use crate::search::filter::{
        FilterComparison, FilterCondition, FilterExpr, FilterLiteral,
    };

    #[test]
    fn parses_boolean_precedence() {
        let expression = parse_expression(
            "license = MIT OR downloads >= 100 AND open_source = true",
        )
        .unwrap();

        let FilterExpr::Or(expressions) = expression else {
            panic!("expected an OR expression");
        };
        assert_eq!(expressions.len(), 2);
        assert!(matches!(expressions[1], FilterExpr::And(_)));
    }

    #[test]
    fn parses_quoted_and_list_values() {
        let expression = parse_expression(
            r#"name = "value with spaces" AND categories IN [fabric, "forge"]"#,
        )
        .unwrap();

        let FilterExpr::And(expressions) = expression else {
            panic!("expected an AND expression");
        };
        let FilterExpr::Predicate(predicate) = &expressions[0] else {
            panic!("expected a predicate");
        };
        assert!(matches!(
            &predicate.condition,
            FilterCondition::Compare {
                value: FilterLiteral::String(value),
                ..
            } if value == "value with spaces"
        ));
    }

    #[test]
    fn parses_unary_not_with_quoted_field() {
        let expression =
            parse_expression(r#"NOT"project_id"="8xOSkvVU""#).unwrap();

        let FilterExpr::Not(expression) = expression else {
            panic!("expected a NOT expression");
        };
        let FilterExpr::Predicate(predicate) = *expression else {
            panic!("expected a predicate");
        };
        assert_eq!(predicate.field.as_str(), "project_id");
        assert!(matches!(
            predicate.condition,
            FilterCondition::Compare {
                comparison: FilterComparison::Equal,
                value: FilterLiteral::String(value),
            } if value == "8xOSkvVU"
        ));
    }

    #[test]
    fn does_not_parse_not_prefix_in_field_name_as_operator() {
        let expression = parse_expression("notification = true").unwrap();

        let FilterExpr::Predicate(predicate) = expression else {
            panic!("expected a predicate");
        };
        assert_eq!(predicate.field.as_str(), "notification");
    }

    #[test]
    fn preserves_list_values_and_trailing_comma() {
        #[rustfmt::skip]
        let FilterExpr::Predicate(predicate) = parse_expression("categories nOt iN [fabric, forge,]").unwrap() // typos:ignore

        else {
            panic!("expected a predicate");
        };
        assert_eq!(
            predicate.condition,
            FilterCondition::In {
                values: vec![
                    FilterLiteral::String("fabric".into()),
                    FilterLiteral::String("forge".into()),
                ],
                negated: true,
            }
        );
        assert!(parse_expression("categories IN []").is_err());
    }

    #[test]
    fn preserves_repeated_unary_not() {
        let FilterExpr::Not(expression) =
            parse_expression("NOT NOT open_source = true").unwrap()
        else {
            panic!("expected an outer NOT expression");
        };
        assert!(matches!(*expression, FilterExpr::Not(_)));
    }

    #[test]
    fn rejects_deeply_nested_expressions() {
        let not_chain = format!("{}x = 1", "NOT ".repeat(200_000));
        assert!(parse_expression(&not_chain).is_err());

        let nested_not =
            format!("{}x = 1{}", "NOT (".repeat(100_000), ")".repeat(100_000));
        assert!(parse_expression(&nested_not).is_err());

        let nested_or = format!(
            "{}x = 1{}",
            "x = 1 OR (".repeat(100_000),
            ")".repeat(100_000)
        );
        assert!(parse_expression(&nested_or).is_err());

        let shallow = format!("{}x = 1", "NOT ".repeat(100));
        assert!(parse_expression(&shallow).is_ok());

        let parenthesized = |levels| {
            format!("{}x = 1{}", "(".repeat(levels), ")".repeat(levels))
        };
        assert!(parse_expression(&parenthesized(127)).is_ok());
        assert!(parse_expression(&parenthesized(129)).is_err());

        let sibling_groups = vec!["(x = 1 AND y = 2)"; 500].join(" OR ");
        assert!(parse_expression(&sibling_groups).is_ok());
    }
}
