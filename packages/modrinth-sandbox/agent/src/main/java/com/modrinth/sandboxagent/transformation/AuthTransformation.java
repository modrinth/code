package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.MinecraftVersionInfo;
import com.modrinth.sandboxagent.transformer.TransformerMap;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.*;

import java.util.ListIterator;

public class AuthTransformation {

    public static void register(TransformerMap transformerMap, MinecraftVersionInfo minecraftVersionInfo) {
        // Transform authlib 1.x
        transformerMap.registerMethod("com/mojang/authlib/HttpAuthenticationService", "constantURL", "(Ljava/lang/String;)Ljava/net/URL;", AuthTransformation::transform);
    }

    private static boolean transform(MethodNode method, boolean needsFrames, boolean isStatic) {
        ListIterator<AbstractInsnNode> it = method.instructions.iterator();
        it.add(new VarInsnNode(Opcodes.ALOAD, isStatic ? 0 : 1));
        it.add(new MethodInsnNode(Opcodes.INVOKESTATIC, "com/modrinth/sandboxagent/bootstrapimpl/AuthImpl",
                "modifyConstantUrl", "(Ljava/lang/String;)Ljava/lang/String;"));
        it.add(new VarInsnNode(Opcodes.ASTORE, isStatic ? 0 : 1));
        return true;
    }


}
