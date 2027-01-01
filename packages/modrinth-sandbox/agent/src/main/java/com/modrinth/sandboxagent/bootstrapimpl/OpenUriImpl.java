package com.modrinth.sandboxagent.bootstrapimpl;

import java.net.URI;
import java.util.concurrent.CompletableFuture;

public class OpenUriImpl {

    public static boolean openUri(URI uri) {
        String scheme = uri.getScheme();
        if ("http".equals(scheme) || "https".equals(scheme) || "file".equals(scheme) || "steam".equals(scheme)
            || "signalrgb".equals(scheme)) {
            CompletableFuture.runAsync(() -> SandboxApi.getOrInit().openUri(uri));
            return true;
        }
        return false;
    }

}
