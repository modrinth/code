package com.modrinth.sandboxagent.transformer;

import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.commons.ClassRemapper;
import org.objectweb.asm.commons.SimpleRemapper;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.InsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;

import java.lang.instrument.ClassFileTransformer;
import java.security.ProtectionDomain;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.ListIterator;

public class TransformerMap implements ClassFileTransformer {

    private static final class ClassTransformation {
        private final List<Class<?>> merge = new ArrayList<>();
        private final HashMap<String, HashMap<String, MethodTransformer>> methodTransforms = new HashMap<>();
    }

    private final HashMap<String, ClassTransformation> transformers = new HashMap<>();

    public void registerMethod(String className, String method, String desc, MethodTransformer transformer) {
        ClassTransformation transformation = transformers.computeIfAbsent(className, k -> new ClassTransformation());
        HashMap<String, MethodTransformer> byDesc = transformation.methodTransforms.computeIfAbsent(method, k -> new HashMap<>());
        byDesc.put(desc, transformer);
    }

    public void mergeFrom(String className, Class<?> from) {
        ClassTransformation transformation = transformers.computeIfAbsent(className, k -> new ClassTransformation());
        transformation.merge.add(from);
    }

    @Override
    public byte[] transform(ClassLoader classLoader, String className, Class<?> clazz, ProtectionDomain protectionDomain, byte[] classBytes) {
        ClassTransformation transformation = transformers.get(className);
        if (transformation == null) {
            return null;
        }

        final ClassNode classNode = new ClassNode();
        ClassReader reader = new ClassReader(classBytes);
        reader.accept(classNode, 0);

        try {
            boolean modified = false;

            int i = 0;
            for (Class<?> mergeClass : transformation.merge) {
                i += 1;

                String mergeClassName = mergeClass.getName().replace('.', '/');
                ClassReader mergeReader = new ClassReader(mergeClassName);
                final ClassNode mergeNode = new ClassNode();
                final SimpleRemapper simpleRemapper = new SimpleRemapper(Opcodes.ASM9, mergeClassName, className);
                final ClassRemapper classRemapper = new ClassRemapper(mergeNode, simpleRemapper);
                mergeReader.accept(classRemapper, 0);

                for (FieldNode field : mergeNode.fields) {
                    if (!field.name.startsWith("modrinthSandboxAgent$")) {
                        throw new RuntimeException("Merge class has field without prefix: " + field.name);
                    }
                    field.access &= ~(Opcodes.ACC_FINAL);
                    classNode.fields.add(field);
                    modified = true;
                }

                for (MethodNode method : mergeNode.methods) {
                    if (method.name.equals("<init>")) {
                        continue;
                    }
                    if (method.name.equals("<clinit>")) {
                        method.name = "modrinthSandboxAgent$clinit$"+i;
                        invokeAtEndOfClinit(classNode, method);
                    }
                    if (!method.name.startsWith("modrinthSandboxAgent$") && !method.name.startsWith("lambda$modrinthSandboxAgent$")) {
                        throw new RuntimeException("Merge class has method without prefix: " + method.name);
                    }
                    classNode.methods.add(method);
                    modified = true;
                }
            }

            for (MethodNode method : classNode.methods) {
                HashMap<String, MethodTransformer> byDesc = transformation.methodTransforms.get(method.name);
                if (byDesc == null) {
                    continue;
                }

                MethodTransformer transformer = byDesc.get(method.desc);
                if (transformer == null) {
                    continue;
                }

                boolean isStatic = (method.access & Opcodes.ACC_STATIC) != 0;

                modified |= transformer.transformMethod(method, (classNode.version & 0xFFFF) >= 50, isStatic);
            }

            if (!modified) {
                return null;
            }

            ClassWriter classWriter = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
            classNode.accept(classWriter);
            return classWriter.toByteArray();
        } catch (Throwable t) {
            System.out.println("Exception while transforming " + className);
            t.printStackTrace();
            return null;
        }
    }

    private static void invokeAtEndOfClinit(ClassNode classNode, MethodNode method) {
        MethodNode existingClinit = null;
        for (MethodNode methodNode : classNode.methods) {
            if (methodNode.name.equals("<clinit>")) {
                existingClinit = methodNode;
                break;
            }
        }
        if (existingClinit == null) {
            existingClinit = new MethodNode(Opcodes.ACC_STATIC, "<clinit>", "()V", null, null);
            existingClinit.instructions.add(new InsnNode(Opcodes.RETURN));
            classNode.methods.add(existingClinit);
        }

        ListIterator<AbstractInsnNode> instructions = existingClinit.instructions.iterator();
        while (instructions.hasNext()) {
            instructions.next();
        }
        while (instructions.hasPrevious()) {
            AbstractInsnNode insn = instructions.previous();
            if (insn.getOpcode() == Opcodes.RETURN) {
                instructions.add(new MethodInsnNode(Opcodes.INVOKESTATIC, classNode.name, method.name, "()V"));
                break;
            }
        }
    }
}
