package com.modrinth.sandboxagent.bootstrapimpl;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;

public class DropFileImpl {

    public static List<Object> accessPaths(List<Object> list) {
        if (list.isEmpty()) {
            return list;
        }

        boolean changed = false;
        List<CompletableFuture<Object>> futureList = new ArrayList<>();

        SandboxApi sandboxApi = SandboxApi.getOrInit();

        for (Object o : list) {
            Path path;
            Class<?> srcType;

            if (o instanceof Path) {
                path = (Path) o;
                srcType = Path.class;
            } else if (o instanceof File) {
                path = ((File) o).toPath();
                srcType = File.class;
            } else if (o instanceof String) {
                path = Paths.get((String) o);
                srcType = String.class;
            } else {
                futureList.add(CompletableFuture.completedFuture(o));
                continue;
            }

            if (!Files.isReadable(path)) {
                futureList.add(CompletableFuture.supplyAsync(() -> sandboxApi.tryRequestAccess(path))
                                                .thenApply(newPath -> {
                                                    if (srcType == Path.class) {
                                                        return newPath;
                                                    } else if (srcType == File.class) {
                                                        return newPath.toFile();
                                                    } else if (srcType == String.class) {
                                                        return newPath.toString();
                                                    } else {
                                                        return null;
                                                    }
                                                }));
                changed = true;
            } else {
                futureList.add(CompletableFuture.completedFuture(o));
            }
        }

        if (!changed) {
            return list;
        }

        List<Object> newList = new ArrayList<>();
        for (CompletableFuture<Object> future : futureList) {
            Object o = future.join();
            if (o != null) {
                newList.add(o);
            }
        }
        return newList;
    }

}
