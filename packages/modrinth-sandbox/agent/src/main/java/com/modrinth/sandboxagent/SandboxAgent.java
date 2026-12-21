package com.modrinth.sandboxagent;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.lang.instrument.Instrumentation;
import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.jar.JarOutputStream;

import com.modrinth.sandboxagent.bootstrapimpl.SandboxApi;
import com.modrinth.sandboxagent.transformation.*;
import com.modrinth.sandboxagent.transformer.TransformerMap;

public class SandboxAgent {
    public static void premain(String agentArgs, Instrumentation inst) {
        instrument(inst);
    }

    private static void instrument(Instrumentation inst) {
        // We need to transform WindowsLinkSupport ASAP because Java calls toRealPath internally.
        // Doing this later causes createImplementationJarFile to fail on Java 25
        if (System.getProperty("modrinth.sandboxagent.transform.windowsrealpathfix", "").equals("true")) {
            fixWindowsRealPath(inst);
        }

        try {
            JarFile jarFile = createImplementationJarFile();
            inst.appendToBootstrapClassLoaderSearch(jarFile);
        } catch (Exception e) {
            System.err.println("Unable to add implementation package to bootstrap classpath");
            e.printStackTrace();
            return;
        }

        TransformerMap transformerMap = new TransformerMap();

        String minecraftVersionJson = readResourceToString("/version.json");
        MinecraftVersionInfo minecraftVersionInfo = new MinecraftVersionInfo(minecraftVersionJson);

        boolean transformOpenUri = System.getProperty("modrinth.sandboxagent.transform.openuri", "").equals("true");
        if (transformOpenUri) {
            // Replaces Util$OS#openUri with sandbox api call
            OpenUriTransformation.register(transformerMap, minecraftVersionInfo);
            // Replaces running open commands (xdg-open, rundll32, etc.) with sandbox api call
            ProcessBuilderTransformation.register(transformerMap);
            // Replaces awt Desktop#browse/open with sandbox api call
            AwtDesktopTransformation.register(transformerMap);
        }
        if (System.getProperty("modrinth.sandboxagent.transform.dragdrop", "").equals("true")) {
            // Requests access to certain files outside the sandbox when drag-dropping
            DropFileTransformation.register(transformerMap, minecraftVersionInfo);
        }
        if (System.getProperty("modrinth.sandboxagent.transform.filedialog", "").equals("true")) {
            // Transform various file dialog APIs (SDL, NFD, TFD) to use our api instead
            FileDialogTransformation.register(transformerMap);
        }
        if (System.getProperty("modrinth.sandboxagent.transform.auth", "").equals("true")) {
            // Replaces realms url generation to point to sandbox api
            RealmsTransformation.register(transformerMap, minecraftVersionInfo);
            // Modifies auth code on older versions of Minecraft to use our proxy
            AuthTransformation.register(transformerMap, minecraftVersionInfo);
        }

        inst.addTransformer(transformerMap, true);

        if (transformOpenUri) {
            // ProcessBuilder might have been loaded before our transformer was added
            try {
                inst.retransformClasses(ProcessBuilder.class);
            } catch (Throwable t) {
                System.err.println("Unable to transform ProcessBuilder");
                t.printStackTrace();
            }
        }
    }

    private static void fixWindowsRealPath(Instrumentation inst) {
        TransformerMap transformerMap = new TransformerMap();
        WindowsRealPathFixTransformation.register(transformerMap);
        inst.addTransformer(transformerMap, true);

        // WindowsLinkSupport might have been loaded before our transformer was added
        try {
            inst.retransformClasses(Class.forName("sun.nio.fs.WindowsLinkSupport", false, null));
        } catch (ClassNotFoundException ignored) {
        } catch (Throwable t) {
            System.err.println("Unable to transform WindowsLinkSupport");
            t.printStackTrace();
        }
    }

    public static JarFile createImplementationJarFile() throws URISyntaxException, IOException {
        File fullJarFile = new File(SandboxAgent.class.getProtectionDomain().getCodeSource().getLocation().toURI());

        Path tempImplementationJar = Files.createTempFile("modrinth-sandbox-agent-implementation-", ".jar");
        tempImplementationJar.toFile().deleteOnExit();

        try (JarFile jarInput = new JarFile(fullJarFile);
            JarOutputStream jarOutput = new JarOutputStream(Files.newOutputStream(tempImplementationJar))
        ) {
            byte[] buffer = new byte[4096];

            Enumeration<JarEntry> entries = jarInput.entries();
            while (entries.hasMoreElements()) {
                JarEntry entry = entries.nextElement();

                String name = entry.getName();
                if (!name.startsWith("com/modrinth/sandboxagent/bootstrapimpl/")) {
                    continue;
                }

                jarOutput.putNextEntry(new JarEntry(name));

                try (InputStream is = jarInput.getInputStream(entry)) {
                    // is.transferTo(jarOutput)
                    int read;
                    while ((read = is.read(buffer, 0, buffer.length)) >= 0) {
                        jarOutput.write(buffer, 0, read);
                    }
                }

                jarOutput.closeEntry();
            }
        }

        return new JarFile(tempImplementationJar.toFile());
    }

    public static String readResourceToString(String file) {
        try (InputStream is = SandboxAgent.class.getResourceAsStream(file)) {
            if (is == null) {
                return null;
            }
            return SandboxApi.readInputStreamToString(is);
        } catch (IOException ignored) {}
        return null;
    }


}
