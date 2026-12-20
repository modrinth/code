package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.MinecraftVersionInfo;
import com.modrinth.sandboxagent.bootstrapimpl.SandboxApi;
import com.modrinth.sandboxagent.transformer.TransformerMap;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.*;

import java.util.ListIterator;

public class RealmsTransformation {

    public static void register(TransformerMap transformerMap, MinecraftVersionInfo minecraftVersionInfo) {
        String[] descs = new String[]{
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            "(Ljava/lang/String;Ljava/lang/String;Z)Ljava/lang/String;"
        };

        for (String desc : descs) {
            // Mojang
            transformerMap.registerMethod("com/mojang/realmsclient/client/RealmsClient", "url", desc, RealmsTransformation::transform);
            // Intermediary
            transformerMap.registerMethod("net/minecraft/class_4341", "method_21007", desc, RealmsTransformation::transform);
            // Intermediary (new)
            transformerMap.registerMethod("net/minecraft/class_4341", "method_68464", desc, RealmsTransformation::transform);
            // SRG
            transformerMap.registerMethod("net/minecraft/src/C_3223_", "m_87203_", desc, RealmsTransformation::transform);
            // Old MCP (Intermediary)
            transformerMap.registerMethod("com/mojang/realmsclient/client/RealmsClient", "func_224907_b", desc, RealmsTransformation::transform);
        }

        // Note: Prior to 1.14, realms was a separate unobfuscated jar. Thus, the Mojang mapping
        // will apply to 1.13 and below instead of the obfuscated mappings below (method_68464)

        Transformation.registerObfuscated(transformerMap, RealmsTransformation::transform,
                minecraftVersionInfo, "/com/modrinth/sandboxagent/method_21007.csv");
        Transformation.registerObfuscated(transformerMap, RealmsTransformation::transform,
                minecraftVersionInfo, "/com/modrinth/sandboxagent/method_68464.csv");
    }

    private static boolean transform(MethodNode method, boolean needsFrames, boolean isStatic) {
        ListIterator<AbstractInsnNode> it = method.instructions.iterator();
        final LabelNode after = new LabelNode();
        it.add(new VarInsnNode(Opcodes.ALOAD, isStatic ? 0 : 1));
        it.add(new VarInsnNode(Opcodes.ALOAD, isStatic ? 1 : 2));
        it.add(new MethodInsnNode(Opcodes.INVOKESTATIC, "com/modrinth/sandboxagent/bootstrapimpl/RealmsImpl",
                "createUrl", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"));
        it.add(new InsnNode(Opcodes.DUP));
        it.add(new JumpInsnNode(Opcodes.IFNULL, after)); // If null, jump to after to skip early return
        it.add(new InsnNode(Opcodes.ARETURN));
        it.add(after);
        if (needsFrames) it.add(new FrameNode(Opcodes.F_SAME1, 0, null, 1, new Object[]{"java/lang/String"}));
        it.add(new InsnNode(Opcodes.POP)); // pop the extra stack value that would have been returned by ARETURN
        return true;
    }

}
