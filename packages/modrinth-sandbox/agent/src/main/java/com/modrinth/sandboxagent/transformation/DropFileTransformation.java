package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.MinecraftVersionInfo;
import com.modrinth.sandboxagent.bootstrapimpl.SandboxApi;
import com.modrinth.sandboxagent.transformer.TransformerMap;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.*;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.ListIterator;
import java.util.concurrent.CompletableFuture;

public class DropFileTransformation {

    public static void register(TransformerMap transformerMap, MinecraftVersionInfo minecraftVersionInfo) {
        String[] descs = new String[]{"(JLjava/util/List;)V", "(JLjava/util/List;I)V"};
        for (String desc : descs) {
            // Mojang
            transformerMap.registerMethod("net/minecraft/client/MouseHandler", "onDrop", desc, DropFileTransformation::transform);

            // Intermediary
            transformerMap.registerMethod("net/minecraft/class_312", "method_29616", desc, DropFileTransformation::transform);
            // SRG
            transformerMap.registerMethod("net/minecraft/src/C_3397_", "m_91539_", desc, DropFileTransformation::transform);
            // Old MCP (Intermediary)
            transformerMap.registerMethod("net/minecraft/client/MouseHelper", "func_238228_a_", desc, DropFileTransformation::transform);
            // Old MCP (Unobfuscated)
            transformerMap.registerMethod("net/minecraft/client/MouseHelper", "addPacksToScreen", desc, DropFileTransformation::transform);
        }

        Transformation.registerObfuscated(transformerMap, DropFileTransformation::transform,
                minecraftVersionInfo, "/com/modrinth/sandboxagent/method_29616.csv");
    }

    private static boolean transform(MethodNode method, boolean needsFrames, boolean isStatic) {
        ListIterator<AbstractInsnNode> it = method.instructions.iterator();
        it.add(new VarInsnNode(Opcodes.ALOAD, isStatic ? 2 : 3));
        it.add(new MethodInsnNode(Opcodes.INVOKESTATIC, "com/modrinth/sandboxagent/bootstrapimpl/DropFileImpl",
                "accessPaths", "(Ljava/util/List;)Ljava/util/List;"));
        it.add(new VarInsnNode(Opcodes.ASTORE, isStatic ? 2 : 3));
        return true;
    }

}
