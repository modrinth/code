package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.bootstrapimpl.AwtDesktopImpl;
import com.modrinth.sandboxagent.transformer.TransformerMap;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.*;

import java.io.File;
import java.net.URI;
import java.util.ListIterator;
import java.util.function.Predicate;

public class AwtDesktopTransformation {

    public static void register(TransformerMap transformerMap) {
        String desktop = "java/awt/Desktop";

        Transformation.registerOverwriteConditional(transformerMap, desktop, "browse", "(Ljava/net/URI;)V", AwtDesktopImpl.class, "browse");
        Transformation.registerOverwriteConditional(transformerMap, desktop, "open", "(Ljava/io/File;)V", AwtDesktopImpl.class, "open");
        Transformation.registerOverwriteConditional(transformerMap, desktop, "browseFileDirectory", "(Ljava/io/File;)V", AwtDesktopImpl.class, "browseFileDirectory");
    }

}
