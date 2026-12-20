package com.modrinth.sandboxagent.transformer;

import org.objectweb.asm.tree.MethodNode;

public interface MethodTransformer {

    boolean transformMethod(MethodNode methodNode, boolean needsFrames, boolean isStatic);

}
