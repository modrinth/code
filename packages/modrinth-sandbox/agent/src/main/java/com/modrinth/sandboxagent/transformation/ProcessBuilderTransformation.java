package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.transformer.TransformerMap;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.*;

import java.util.ListIterator;

public class ProcessBuilderTransformation {

    public static void register(TransformerMap transformerMap) {
        // Runtime#exec also uses this
        transformerMap.registerMethod("java/lang/ProcessBuilder", "start", "()Ljava/lang/Process;", ProcessBuilderTransformation::transform);
    }

    private static boolean transform(MethodNode method, boolean needsFrames, boolean isStatic) {
        ListIterator<AbstractInsnNode> it = method.instructions.iterator();
        final LabelNode after = new LabelNode();
        it.add(new VarInsnNode(Opcodes.ALOAD, 0));
        it.add(new MethodInsnNode(Opcodes.INVOKESTATIC, "com/modrinth/sandboxagent/bootstrapimpl/ProcessBuilderImpl", "redirectProcessBuilder", "(Ljava/lang/ProcessBuilder;)Ljava/lang/Process;"));
        it.add(new InsnNode(Opcodes.DUP));
        it.add(new JumpInsnNode(Opcodes.IFNULL, after)); // If null, jump to after to start the process normally
        it.add(new InsnNode(Opcodes.ARETURN));
        it.add(after);
        if (needsFrames) it.add(new FrameNode(Opcodes.F_SAME1, 0, null, 1, new Object[]{"java/lang/Process"}));
        it.add(new InsnNode(Opcodes.POP)); // pop the extra stack value that would have been returned by ARETURN
        return true;
    }

}
