package com.modrinth.sandboxagent.transformer;

import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.MethodNode;

import java.util.ListIterator;

public interface MethodTransformer {

    boolean transformMethod(MethodNode methodNode, boolean needsFrames, boolean isStatic);

}
