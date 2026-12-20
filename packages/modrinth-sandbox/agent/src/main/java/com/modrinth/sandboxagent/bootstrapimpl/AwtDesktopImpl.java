package com.modrinth.sandboxagent.bootstrapimpl;

import java.io.File;
import java.net.URI;

public class AwtDesktopImpl {

    public static boolean browse(URI uri) {
        return uri != null && OpenUriImpl.openUri(uri);
    }

    public static boolean open(File file) {
        return file != null && file.exists() && OpenUriImpl.openUri(file.toURI());
    }

    public static boolean browseFileDirectory(File file) {
        if (file == null || !file.exists()) {
            return false;
        }
        File directory = file.getAbsoluteFile().getParentFile();
        return directory != null && OpenUriImpl.openUri(directory.toURI());
    }

}
