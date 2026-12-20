package com.modrinth.sandboxagent.bootstrapimpl;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.MalformedURLException;
import java.net.URI;
import java.net.URISyntaxException;
import java.net.URL;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.concurrent.CompletableFuture;

public class ProcessBuilderImpl {

    // At least two characters, so that drive letters aren't detected as a scheme
    private static final Pattern HAS_SCHEME = Pattern.compile("^[a-zA-Z][a-zA-Z0-9+.-]+:.*", Pattern.DOTALL);
    private static final Pattern RUNDLL32 = Pattern.compile("^\"?([^\",]+)\"?\\s*,\\s*(\\w+)\\s+(.+)$", Pattern.DOTALL);

    // Called by ProcessBuilderTransformation
    public static Process redirectProcessBuilder(ProcessBuilder processBuilder) {
        try {
            List<String> command = new ArrayList<>(processBuilder.command());
            if (command.contains(null)) {
                return null;
            }

            if (!run(command, processBuilder.directory())) {
                return null;
            }

            System.out.println("Using launcher SandboxApi to handle open command: " + command.get(0));
            return new CompletedProcess();
        } catch (Throwable t) {
            t.printStackTrace();
            return null;
        }
    }

    // Returns true if the command was successfully parsed and run
    public static boolean run(List<String> command, File directory) {
        if (command.isEmpty()) {
            return false;
        }

        List<String> args = command.subList(1, command.size());
        switch (baseName(command.get(0))) {
            case "open":
            case "xdg-open":
            case "exo-open":
            case "gnome-open":
            case "gvfs-open":
            case "kde-open":
            case "kde-open5":
            case "kde-open6":
            case "sensible-browser":
            case "x-www-browser":
            case "www-browser":
            case "wslview":
                return runSingle(args, directory);
            case "gio":
                return runSubcommand(args, directory, "open");
            case "kfmclient":
                return runSubcommand(args, directory, "exec", "openurl");
            case "rundll32":
                return runRundll32(args, directory);
            case "explorer":
                return runExplorer(args, directory);
            default:
                return false;
        }
    }

    private static boolean runSingle(List<String> args, File directory) {
        if (!args.isEmpty() && args.get(0).equals("--")) {
            args = args.subList(1, args.size());
        }
        if (args.size() != 1 || args.get(0).startsWith("-")) {
            return false;
        }
        return runTarget(args.get(0), directory);
    }

    private static boolean runSubcommand(List<String> args, File directory, String... subcommands) {
        if (args.isEmpty()) {
            return false;
        }
        for (String subcommand : subcommands) {
            if (args.get(0).equalsIgnoreCase(subcommand)) {
                return runSingle(args.subList(1, args.size()), directory);
            }
        }
        return false;
    }

    private static boolean runRundll32(List<String> args, File directory) {
        Matcher matcher = RUNDLL32.matcher(String.join(" ", args).trim());
        if (!matcher.matches()) {
            return false;
        }

        String library = baseName(matcher.group(1).trim());
        if (library.endsWith(".dll")) {
            library = library.substring(0, library.length() - ".dll".length());
        }
        String function = matcher.group(2).toLowerCase(Locale.ROOT);

        boolean opens;
        if (library.equals("url")) {
            opens = function.equals("fileprotocolhandler") || function.equals("fileprotocolhandlera")
                    || function.equals("openurl") || function.equals("openurla");
        } else if (library.equals("shell32")) {
            opens = function.equals("shellexec_rundll") || function.equals("shellexec_rundlla")
                    || function.equals("shellexec_rundllw");
        } else {
            opens = false;
        }
        return opens && runTarget(matcher.group(3), directory);
    }

    private static boolean runExplorer(List<String> args, File directory) {
        String joined = String.join(" ", args).trim();
        boolean select = false;

        String[] split = joined.split(",", 2);
        if (split.length >= 2 && split[0].startsWith("/")) {
            if (split[0].equalsIgnoreCase("/select")) {
                select = true;
            }
            joined = split[1];
        }

        joined = joined.trim();

        if (!joined.isEmpty()) {
            URI target = parseTarget(joined, directory);
            if (target != null) {
                return openUri(target, select);
            } else {
                return false;
            }
        }

        if (directory == null) {
            return false;
        }
        return openUri(directory.getAbsoluteFile().toURI(), false);
    }

    private static boolean runTarget(String target, File directory) {
        return openUri(parseTarget(target, directory), false);
    }

    public static boolean openUri(URI uri, boolean selectFileInFolder) {
        if (uri == null) {
             return false;
         }
        String scheme = uri.getScheme();
        if ("http".equals(scheme) || "https".equals(scheme) || "file".equals(scheme) || "steam".equals(scheme)
                || "signalrgb".equals(scheme)) {
            CompletableFuture.runAsync(() -> SandboxApi.getOrInit().openUri(uri, selectFileInFolder));
            return true;
        }
        return false;
    }

    private static URI parseTarget(String target, File directory) {
        target = unquote(target.trim());
        if (target.isEmpty()) {
            return null;
        }

        if (hasScheme(target)) {
            try {
                return new URI(target);
            } catch (URISyntaxException ignored) {}
            try {
                // Escapes characters which aren't allowed
                URL url = new URL(target);
                return new URI(url.getProtocol(), url.getUserInfo(), url.getHost(), url.getPort(),
                        url.getPath(), url.getQuery(), url.getRef());
            } catch (URISyntaxException | MalformedURLException e) {
                return null;
            }
        }

        File file = new File(target);
        if (!file.isAbsolute() && directory != null) {
            file = new File(directory, target);
        }
        return file.getAbsoluteFile().toURI();
    }

    private static boolean hasScheme(String target) {
        return HAS_SCHEME.matcher(target).matches();
    }

    private static String unquote(String string) {
        if (string.length() >= 2 && string.startsWith("\"") && string.endsWith("\"")) {
            return string.substring(1, string.length() - 1);
        }
        return string;
    }

    private static String baseName(String path) {
        path = unquote(path.trim());
        path = path.substring(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
        path = path.toLowerCase(Locale.ROOT);
        if (path.endsWith(".exe")) {
            path = path.substring(0, path.length() - ".exe".length());
        }
        return path;
    }

    private static final class CompletedProcess extends Process {
        private final OutputStream stdin = new ByteArrayOutputStream();
        private final InputStream stdout = new ByteArrayInputStream(new byte[0]);
        private final InputStream stderr = new ByteArrayInputStream(new byte[0]);

        @Override
        public OutputStream getOutputStream() {
            return this.stdin;
        }

        @Override
        public InputStream getInputStream() {
            return this.stdout;
        }

        @Override
        public InputStream getErrorStream() {
            return this.stderr;
        }

        @Override
        public int waitFor() {
            return 0;
        }

        @Override
        public int exitValue() {
            return 0;
        }

        @Override
        public void destroy() {}
    }

}
