package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.transformer.TransformerMap;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.FrameNode;
import org.objectweb.asm.tree.InsnNode;
import org.objectweb.asm.tree.JumpInsnNode;
import org.objectweb.asm.tree.LabelNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.objectweb.asm.tree.VarInsnNode;

import java.util.ListIterator;

/*
 * WindowsLinkSupport#getRealPath uses FindFirstFile in order to resolve the names of files
 * This is problematic inside the sandbox because the game may not have permission to list
 * the contents of directories like C:/ or C:/Users. We fix this by elevating and applying
 * a traverse ACL, but if this fails then getRealPath is bound to throw an exception.
 * To address this, we try calling getFinalPath (a wrapper around GetFinalPathNameByHandle)
 * to resolve the path. This is the better method, the only reason why Java doesn't
 * do this is for Windows XP support + some network share stuff we don't care about
 */
public class WindowsRealPathFixTransformation {

    private static final String WINDOWS_LINK_SUPPORT_CLASS = "sun/nio/fs/WindowsLinkSupport";

    public static void register(TransformerMap transformerMap) {
        transformerMap.registerMethod(WINDOWS_LINK_SUPPORT_CLASS, "getRealPath", "(Lsun/nio/fs/WindowsPath;Z)Ljava/lang/String;", WindowsRealPathFixTransformation::transform);
    }

    private static boolean transform(MethodNode method, boolean needsFrames, boolean isStatic) {
        if (!hasGetFinalPath(method)) {
            return false;
        }

        final LabelNode skip = new LabelNode();
        final LabelNode after = new LabelNode();
        ListIterator<AbstractInsnNode> it = method.instructions.iterator();
        it.add(new VarInsnNode(Opcodes.ILOAD, isStatic ? 1 : 2));
        it.add(new JumpInsnNode(Opcodes.IFEQ, skip)); // skip if resolveLinks is false
        it.add(new VarInsnNode(Opcodes.ALOAD, isStatic ? 0 : 1));
        it.add(new MethodInsnNode(Opcodes.INVOKESTATIC, WINDOWS_LINK_SUPPORT_CLASS, "getFinalPath", "(Lsun/nio/fs/WindowsPath;)Ljava/lang/String;"));
        it.add(new InsnNode(Opcodes.DUP));
        it.add(new JumpInsnNode(Opcodes.IFNULL, after)); // If null, jump to after to resolve the path normally
        it.add(new InsnNode(Opcodes.ARETURN));
        it.add(after);
        if (needsFrames) it.add(new FrameNode(Opcodes.F_SAME1, 0, null, 1, new Object[]{"java/lang/String"}));
        it.add(new InsnNode(Opcodes.POP)); // pop the extra stack value that would have been returned by ARETURN
        it.add(skip);
        if (needsFrames) it.add(new FrameNode(Opcodes.F_SAME, 0, null, 0, null));

        return true;
    }

    private static boolean hasGetFinalPath(MethodNode method) {
        for (AbstractInsnNode node : method.instructions) {
            if (!(node instanceof MethodInsnNode)) {
                continue;
            }
            MethodInsnNode methodNode = (MethodInsnNode) node;
            if (!methodNode.name.equals("getFinalPath")) {
                continue;
            }
            if (!methodNode.owner.equals(WINDOWS_LINK_SUPPORT_CLASS)) {
                continue;
            }
            if (!methodNode.desc.equals("(Lsun/nio/fs/WindowsPath;)Ljava/lang/String;")) {
                continue;
            }
            return true;
        }
        return false;
    }

}
