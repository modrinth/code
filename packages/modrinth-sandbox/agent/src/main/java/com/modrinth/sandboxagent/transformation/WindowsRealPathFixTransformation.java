package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.transformer.MethodTransformer;
import com.modrinth.sandboxagent.transformer.TransformerMap;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.FrameNode;
import org.objectweb.asm.tree.InsnList;
import org.objectweb.asm.tree.InsnNode;
import org.objectweb.asm.tree.IntInsnNode;
import org.objectweb.asm.tree.JumpInsnNode;
import org.objectweb.asm.tree.LabelNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.objectweb.asm.tree.TryCatchBlockNode;
import org.objectweb.asm.tree.VarInsnNode;

public class WindowsRealPathFixTransformation {

    private static final String WINDOWS_EXCEPTION = "sun/nio/fs/WindowsException";
    private static final String WINDOWS_PATH = "sun/nio/fs/WindowsPath";
    private static final String WINDOWS_FILE_ATTRIBUTES = "sun/nio/fs/WindowsFileAttributes";
    private static final String WINDOWS_NATIVE_DISPATCHER = "sun/nio/fs/WindowsNativeDispatcher";
    private static final String FIRST_FILE = WINDOWS_NATIVE_DISPATCHER + "$FirstFile";

    private static final int ERROR_ACCESS_DENIED = 5;
    private static final int ERROR_INVALID_LEVEL = 124;

    public static void register(TransformerMap transformerMap) {
        register(transformerMap, "getRealPath", "(L" + WINDOWS_PATH + ";Z)Ljava/lang/String;",
            WindowsRealPathFixTransformation::transformGetRealPath);
        register(transformerMap, "getFinalPath", "(L" + WINDOWS_PATH + ";)Ljava/lang/String;",
            WindowsRealPathFixTransformation::transformGetFinalPath);
        register(transformerMap, "resolveAllLinks", "(L" + WINDOWS_PATH + ";)L" + WINDOWS_PATH + ";",
            WindowsRealPathFixTransformation::transformResolveAllLinks);
    }

    private static void register(TransformerMap transformerMap, String method, String desc, MethodTransformer transformer) {
        transformerMap.registerMethod("sun/nio/fs/WindowsLinkSupport", method, desc, (methodNode, needsFrames, isStatic) -> {
            boolean transformed = transformer.transformMethod(methodNode, needsFrames, isStatic);
            if (!transformed) {
                System.err.println("Unable to transform WindowsLinkSupport#" + method);
            }
            return transformed;
        });
    }

    // Catch an AccessDeniedException in the FindFirstFile loop and append the name as-is
    private static boolean transformGetRealPath(MethodNode method, boolean needsFrames, boolean isStatic) {
        AbstractInsnNode findFirstFile = findMethodInsn(method, WINDOWS_NATIVE_DISPATCHER, "FindFirstFile", "(Ljava/lang/String;)L"+FIRST_FILE+";");
        AbstractInsnNode firstFileName = findMethodInsn(method, FIRST_FILE, "name", "()Ljava/lang/String;");
        if (findFirstFile == null || firstFileName == null) {
            return false;
        }

        // Find the `search` (String) local (the current path for this iteration)
        AbstractInsnNode searchLoad = previous(findFirstFile);
        if (isMethodInsn(searchLoad, WINDOWS_PATH, "addPrefixIfNeeded", "(Ljava/lang/String;)Ljava/lang/String;")) {
            searchLoad = previous(searchLoad);
        }
        if (!hasOpcode(searchLoad, Opcodes.ALOAD)) {
            return false;
        }
        int currentPathStringLocal = ((VarInsnNode) searchLoad).var;

        // Find the `sb` (StringBuilder) local
        AbstractInsnNode builderLoad = previous(previous(firstFileName));
        AbstractInsnNode append = next(firstFileName);
        AbstractInsnNode popExtraBuilder = next(append);
        if (!hasOpcode(builderLoad, Opcodes.ALOAD)
            || !isMethodInsn(append, "java/lang/StringBuilder", "append", "(Ljava/lang/String;)Ljava/lang/StringBuilder;")
            || !hasOpcode(popExtraBuilder, Opcodes.POP))
        {
            return false;
        }
        int stringBuilderLocal = ((VarInsnNode) builderLoad).var;

        // Find the `next` (int) local
        AbstractInsnNode nextLoad = next(popExtraBuilder);
        AbstractInsnNode minusOne = next(nextLoad);
        AbstractInsnNode compare = next(minusOne);
        if (!hasOpcode(nextLoad, Opcodes.ILOAD)
            || !hasOpcode(minusOne, Opcodes.ICONST_M1)
            || !hasOpcode(compare, Opcodes.IF_ICMPEQ)) {
            return false;
        }
        int nextSeparatorLocal = ((VarInsnNode) nextLoad).var;

        TryCatchBlockNode tryCatch = findTryCatch(method, findFirstFile);
        if (tryCatch == null) {
            return false;
        }
        AbstractInsnNode tryExit = previous(tryCatch.handler);
        if (!(tryExit instanceof JumpInsnNode) || !hasOpcode(tryExit, Opcodes.GOTO)) {
            return false;
        }

        InsnList list = new InsnList();
        LabelNode otherError = new LabelNode();
        // if (e.lastError() == ERROR_ACCESS_DENIED)
        list.add(new InsnNode(Opcodes.DUP)); // stack: WindowsException, WindowsException
        list.add(new MethodInsnNode(Opcodes.INVOKEVIRTUAL, WINDOWS_EXCEPTION, "lastError", "()I")); // stack: WindowsException, I
        list.add(new IntInsnNode(Opcodes.BIPUSH, ERROR_ACCESS_DENIED)); // stack: WindowsException, I, I
        list.add(new JumpInsnNode(Opcodes.IF_ICMPNE, otherError)); // stack: WindowsException
        list.add(new InsnNode(Opcodes.POP)); // empty stack
        // sb.setLength(0)
        list.add(new VarInsnNode(Opcodes.ALOAD, stringBuilderLocal));
        list.add(new InsnNode(Opcodes.ICONST_0));
        list.add(new MethodInsnNode(Opcodes.INVOKEVIRTUAL, "java/lang/StringBuilder", "setLength", "(I)V"));
        // sb.append(search)
        list.add(new VarInsnNode(Opcodes.ALOAD, stringBuilderLocal));
        list.add(new VarInsnNode(Opcodes.ALOAD, currentPathStringLocal));
        list.add(new MethodInsnNode(Opcodes.INVOKEVIRTUAL, "java/lang/StringBuilder", "append", "(Ljava/lang/String;)Ljava/lang/StringBuilder;"));
        list.add(new InsnNode(Opcodes.POP));
        // if (next != -1) sb.append('\\');
        list.add(new VarInsnNode(Opcodes.ILOAD, nextSeparatorLocal));
        list.add(new InsnNode(Opcodes.ICONST_M1));
        list.add(new JumpInsnNode(Opcodes.IF_ICMPEQ, ((JumpInsnNode) tryExit).label));
        list.add(new VarInsnNode(Opcodes.ALOAD, stringBuilderLocal));
        list.add(new IntInsnNode(Opcodes.BIPUSH, '\\'));
        list.add(new MethodInsnNode(Opcodes.INVOKEVIRTUAL, "java/lang/StringBuilder", "append", "(C)Ljava/lang/StringBuilder;"));
        list.add(new InsnNode(Opcodes.POP));
        list.add(new JumpInsnNode(Opcodes.GOTO, ((JumpInsnNode) tryExit).label));
        list.add(otherError);
        if (needsFrames) {
            list.add(new FrameNode(Opcodes.F_SAME1, 0, null, 1, new Object[]{WINDOWS_EXCEPTION}));
        }

        method.instructions.insertBefore(next(tryCatch.handler), list);

        return true;
    }

    // Catch an AccessDeniedException and return null, causes getRealPath to fall back to other logic
    private static boolean transformGetFinalPath(MethodNode method, boolean needsFrames, boolean isStatic) {
        for (AbstractInsnNode insn : method.instructions) {
            if (!isMethodInsn(insn, WINDOWS_EXCEPTION, "lastError", "()I")) {
                continue;
            }
            AbstractInsnNode exceptionLoad = previous(insn);
            AbstractInsnNode errorCode = next(insn);
            AbstractInsnNode compare = next(errorCode);
            if (!hasOpcode(exceptionLoad, Opcodes.ALOAD)
                || !(errorCode instanceof IntInsnNode)
                || !hasOpcode(errorCode, Opcodes.BIPUSH)
                || ((IntInsnNode) errorCode).operand != ERROR_INVALID_LEVEL
                || !hasOpcode(compare, Opcodes.IF_ICMPEQ)) {
                continue;
            }

            // if (x.lastError() == ERROR_ACCESS_DENIED) goto afterRethrow;
            InsnList alsoAcceptAccessDenied = new InsnList();
            alsoAcceptAccessDenied.add(new VarInsnNode(Opcodes.ALOAD, ((VarInsnNode) exceptionLoad).var));
            alsoAcceptAccessDenied.add(new MethodInsnNode(Opcodes.INVOKEVIRTUAL, WINDOWS_EXCEPTION, "lastError", "()I"));
            alsoAcceptAccessDenied.add(new IntInsnNode(Opcodes.BIPUSH, ERROR_ACCESS_DENIED));
            alsoAcceptAccessDenied.add(new JumpInsnNode(Opcodes.IF_ICMPEQ, ((JumpInsnNode) compare).label));
            method.instructions.insert(compare, alsoAcceptAccessDenied);
            return true;
        }
        return false;
    }

    // Catch an AccessDeniedException and jump to the `elem++;` line to continue the loop
    // Effectively, we assume anything we can't read isn't a symbolic link
    private static boolean transformResolveAllLinks(MethodNode method, boolean needsFrames, boolean isStatic) {
        AbstractInsnNode getAttributes = findMethodInsn(method, WINDOWS_FILE_ATTRIBUTES, "get", null);
        AbstractInsnNode isSymbolicLink = findMethodInsn(method, WINDOWS_FILE_ATTRIBUTES, "isSymbolicLink", null);
        if (getAttributes == null || isSymbolicLink == null) {
            return false;
        }

        AbstractInsnNode symbolicLinkJump = next(isSymbolicLink);
        if (!(symbolicLinkJump instanceof JumpInsnNode)) {
            return false;
        }

        TryCatchBlockNode tryCatch = findTryCatch(method, getAttributes);
        if (tryCatch == null) {
            return false;
        }

        LabelNode notSymlinkTarget;
        if (symbolicLinkJump.getOpcode() == Opcodes.IFEQ) {
            notSymlinkTarget = ((JumpInsnNode) symbolicLinkJump).label;
        } else if (symbolicLinkJump.getOpcode() == Opcodes.IFNE) {
            notSymlinkTarget = new LabelNode();
            method.instructions.insert(symbolicLinkJump, notSymlinkTarget);
            if (needsFrames) {
                method.instructions.insert(notSymlinkTarget, new FrameNode(Opcodes.F_SAME, 0, null, 0, null));
            }
        } else {
            return false;
        }

        InsnList list = new InsnList();
        LabelNode otherError = new LabelNode();
        // if (x.lastError() == ERROR_ACCESS_DENIED) goto notSymlinkTarget;
        list.add(new InsnNode(Opcodes.DUP)); // stack: WindowsException, WindowsException
        list.add(new MethodInsnNode(Opcodes.INVOKEVIRTUAL, WINDOWS_EXCEPTION, "lastError", "()I")); // stack: WindowsException, I
        list.add(new IntInsnNode(Opcodes.BIPUSH, ERROR_ACCESS_DENIED)); // stack: WindowsException, I, I
        list.add(new JumpInsnNode(Opcodes.IF_ICMPNE, otherError)); // stack: WindowsException
        list.add(new InsnNode(Opcodes.POP)); // empty stack
        list.add(new JumpInsnNode(Opcodes.GOTO, notSymlinkTarget));
        list.add(otherError);
        if (needsFrames) {
            list.add(new FrameNode(Opcodes.F_SAME1, 0, null, 1, new Object[]{WINDOWS_EXCEPTION}));
        }

        method.instructions.insertBefore(next(tryCatch.handler), list);
        return true;
    }

    private static TryCatchBlockNode findTryCatch(MethodNode method, AbstractInsnNode guarded) {
        int index = method.instructions.indexOf(guarded);
        for (TryCatchBlockNode tryCatch : method.tryCatchBlocks) {
            if (WINDOWS_EXCEPTION.equals(tryCatch.type)
                && index >= method.instructions.indexOf(tryCatch.start)
                && index < method.instructions.indexOf(tryCatch.end))
            {
                return tryCatch;
            }
        }
        return null;
    }

    private static AbstractInsnNode findMethodInsn(MethodNode method, String owner, String name, String desc) {
        for (AbstractInsnNode insn : method.instructions) {
            if (isMethodInsn(insn, owner, name, desc)) {
                return insn;
            }
        }
        return null;
    }

    private static boolean isMethodInsn(AbstractInsnNode insn, String owner, String name, String desc) {
        if (!(insn instanceof MethodInsnNode)) {
            return false;
        }
        MethodInsnNode methodInsn = (MethodInsnNode) insn;
        return methodInsn.owner.equals(owner) && methodInsn.name.equals(name) && (desc == null || methodInsn.desc.equals(desc));
    }

    private static boolean hasOpcode(AbstractInsnNode insn, int opcode) {
        return insn != null && insn.getOpcode() == opcode;
    }

    private static AbstractInsnNode next(AbstractInsnNode insn) {
        if (insn == null) {
            return null;
        }
        AbstractInsnNode node = insn.getNext();
        while (node != null && node.getOpcode() < 0) {
            node = node.getNext();
        }
        return node;
    }

    private static AbstractInsnNode previous(AbstractInsnNode insn) {
        if (insn == null) {
            return null;
        }
        AbstractInsnNode node = insn.getPrevious();
        while (node != null && node.getOpcode() < 0) {
            node = node.getPrevious();
        }
        return node;
    }

}
