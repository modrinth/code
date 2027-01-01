package com.modrinth.sandboxagent.lwjglimpl;

import com.modrinth.sandboxagent.bootstrapimpl.FakeNFDPathSetCursor;
import com.modrinth.sandboxagent.bootstrapimpl.SandboxApi;
import org.lwjgl.PointerBuffer;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.util.nfd.*;

import java.io.File;
import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

public class NFDFileDialog {

    private static final Set<Long> modrinthSandboxAgent$overriddenAllocations = ConcurrentHashMap.newKeySet();
    private static final Map<Long, List<String>> modrinthSandboxAgent$overriddenPathSets = new ConcurrentHashMap<>();
    private static final Map<Long, FakeNFDPathSetCursor> modrinthSandboxAgent$overriddenEnums = new ConcurrentHashMap<>();

    private static long modrinthSandboxAgent$allocatePath(String path) {
        long allocation = MemoryUtil.memAddress(MemoryUtil.memUTF8(path));
        modrinthSandboxAgent$overriddenAllocations.add(allocation);
        return allocation;
    }

    public static boolean modrinthSandboxAgent$handleNfdFreeBuffer(ByteBuffer path) {
        return path != null && modrinthSandboxAgent$handleNfdFreeLong(MemoryUtil.memAddress(path));
    }

    public static boolean modrinthSandboxAgent$handleNfdFreeLong(long path) {
        if (modrinthSandboxAgent$overriddenAllocations.remove(path)) {
            MemoryUtil.nmemFree(path);
            return true;
        }
        return false;
    }

    public static OptionalInt modrinthSandboxAgent$handlePathSetGetCount(long pathSet, IntBuffer count) {
        List<String> paths = modrinthSandboxAgent$overriddenPathSets.get(pathSet);
        if (paths == null) {
            return OptionalInt.empty();
        }
        count.put(count.position(), paths.size());
        return OptionalInt.of(NativeFileDialog.NFD_OKAY);
    }

    public static OptionalInt modrinthSandboxAgent$handlePathSetGetCount(long pathSet, int[] count) {
        List<String> paths = modrinthSandboxAgent$overriddenPathSets.get(pathSet);
        if (paths == null) {
            return OptionalInt.empty();
        }
        count[0] = paths.size();
        return OptionalInt.of(NativeFileDialog.NFD_OKAY);
    }

    public static OptionalInt modrinthSandboxAgent$handlePathSetGetPath(long pathSet, int index, PointerBuffer outPath) {
        List<String> paths = modrinthSandboxAgent$overriddenPathSets.get(pathSet);
        if (paths == null) {
            return OptionalInt.empty();
        }
        if (index < 0 || index >= paths.size()) {
            return OptionalInt.of(NativeFileDialog.NFD_ERROR);
        }
        outPath.put(outPath.position(), modrinthSandboxAgent$allocatePath(paths.get(index)));
        return OptionalInt.of(NativeFileDialog.NFD_OKAY);
    }

    public static OptionalInt modrinthSandboxAgent$handlePathSetGetEnum(long pathSet, NFDPathSetEnum outEnumerator) {
        List<String> paths = modrinthSandboxAgent$overriddenPathSets.get(pathSet);
        if (paths == null) {
            return OptionalInt.empty();
        }
        long cursor = MemoryUtil.nmemAllocChecked(1);
        modrinthSandboxAgent$overriddenEnums.put(cursor, new FakeNFDPathSetCursor(paths));
        MemoryUtil.memPutAddress(outEnumerator.address(), cursor);
        return OptionalInt.of(NativeFileDialog.NFD_OKAY);
    }

    public static OptionalInt modrinthSandboxAgent$handlePathSetEnumNext(NFDPathSetEnum enumerator, PointerBuffer outPath) {
        if (enumerator == null) {
            return OptionalInt.empty();
        }
        FakeNFDPathSetCursor cursor = modrinthSandboxAgent$overriddenEnums.get(MemoryUtil.memGetAddress(enumerator.address()));
        if (cursor == null) {
            return OptionalInt.empty();
        }
        synchronized (cursor) {
            if (cursor.next < cursor.paths.size()) {
                outPath.put(outPath.position(), modrinthSandboxAgent$allocatePath(cursor.paths.get(cursor.next++)));
            } else {
                outPath.put(outPath.position(), MemoryUtil.NULL);
            }
        }
        return OptionalInt.of(NativeFileDialog.NFD_OKAY);
    }

    public static boolean modrinthSandboxAgent$handlePathSetFreeEnum(NFDPathSetEnum enumerator) {
        if (enumerator == null) {
            return false;
        }
        long cursor = MemoryUtil.memGetAddress(enumerator.address());
        if (modrinthSandboxAgent$overriddenEnums.remove(cursor) != null) {
            MemoryUtil.nmemFree(cursor);
            MemoryUtil.memPutAddress(enumerator.address(), MemoryUtil.NULL);
            return true;
        }
        return false;
    }

    public static boolean modrinthSandboxAgent$handlePathSetFree(long pathSet) {
        if (modrinthSandboxAgent$overriddenPathSets.remove(pathSet) != null) {
            MemoryUtil.nmemFree(pathSet);
            return true;
        }
        return false;
    }

    public static int modrinthSandboxAgent$handleNfd(PointerBuffer outPath, NFDFilterItem.Buffer filterList, CharSequence defaultPath, boolean save, boolean multiple, boolean directory) {
        System.out.println("Using launcher SandboxApi to handle file dialog");

        String locationString = defaultPath == null ? null : defaultPath.toString();

        List<String> filters = new ArrayList<>();
        if (filterList != null) {
            for (NFDFilterItem item : filterList) {
                for (String individualPattern : item.specString().split("[;,]")) {
                    individualPattern = individualPattern.trim();
                    if (individualPattern.isEmpty()) {
                        continue;
                    }

                    String[] parts = individualPattern.split("\\.");
                    String extension = parts[parts.length - 1];

                    String name = item.nameString();
                    filters.add(extension + "," + name);
                }
            }
        }

        List<Path> paths = SandboxApi.getOrInit().openFileDialog(null, null, save, multiple,
                directory, filters, locationString);

        if (paths == null) {
            return NativeFileDialog.NFD_ERROR;
        } else if (paths.isEmpty()) {
            return NativeFileDialog.NFD_CANCEL;
        } else if (multiple) {
            List<String> pathStrings = new ArrayList<>(paths.size());
            for (Path path : paths) {
                pathStrings.add(path.toString());
            }
            long pathSet = MemoryUtil.nmemAllocChecked(1);
            modrinthSandboxAgent$overriddenPathSets.put(pathSet, pathStrings);
            outPath.put(outPath.position(), pathSet);
            return NativeFileDialog.NFD_OKAY;
        } else {
            outPath.put(outPath.position(), modrinthSandboxAgent$allocatePath(paths.get(0).toString()));
            return NativeFileDialog.NFD_OKAY;
        }
    }

    public static int modrinthSandboxAgent$handleNfdOpen(PointerBuffer outPath, NFDFilterItem.Buffer filterList, ByteBuffer defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, filterList, MemoryUtil.memUTF8Safe(defaultPath), false, false, false);
    }

    public static int modrinthSandboxAgent$handleNfdOpen(PointerBuffer outPath, NFDFilterItem.Buffer filterList, CharSequence defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, filterList, defaultPath, false, false, false);
    }

    public static int modrinthSandboxAgent$handleNfdOpen(PointerBuffer outPath, NFDOpenDialogArgs args) {
        return modrinthSandboxAgent$handleNfd(outPath, args.filterList(), args.defaultPathString(), false, false, false);
    }

    public static int modrinthSandboxAgent$handleNfdOpenMultiple(PointerBuffer outPath, NFDFilterItem.Buffer filterList, ByteBuffer defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, filterList, MemoryUtil.memUTF8Safe(defaultPath), false, true, false);
    }

    public static int modrinthSandboxAgent$handleNfdOpenMultiple(PointerBuffer outPath, NFDFilterItem.Buffer filterList, CharSequence defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, filterList, defaultPath, false, true, false);
    }

    public static int modrinthSandboxAgent$handleNfdOpenMultiple(PointerBuffer outPath, NFDOpenDialogArgs args) {
        return modrinthSandboxAgent$handleNfd(outPath, args.filterList(), args.defaultPathString(), false, true, false);
    }

    private static String modrinthSandboxAgent$makeDefaultPathFromFolderAndName(CharSequence defaultFolder, CharSequence defaultName) {
        StringBuilder path = new StringBuilder();
        if (defaultFolder != null) {
            path.append(defaultFolder);
        } else {
            path.append(System.getProperty("user.dir", "."));
        }

        if (!path.toString().endsWith(File.separator)) {
            path.append(File.separatorChar);
        }

        if (defaultName != null) {
            path.append(defaultName);
        }

        return path.toString();
    }

    public static int modrinthSandboxAgent$handleNfdSave(PointerBuffer outPath, NFDFilterItem.Buffer filterList, ByteBuffer defaultFolder, ByteBuffer defaultName) {
        String defaultPath = modrinthSandboxAgent$makeDefaultPathFromFolderAndName(MemoryUtil.memUTF8Safe(defaultFolder), MemoryUtil.memUTF8Safe(defaultName));
        return modrinthSandboxAgent$handleNfd(outPath, filterList, defaultPath, true, false, false);
    }

    public static int modrinthSandboxAgent$handleNfdSave(PointerBuffer outPath, NFDFilterItem.Buffer filterList, CharSequence defaultFolder, CharSequence defaultName) {
        String defaultPath = modrinthSandboxAgent$makeDefaultPathFromFolderAndName(defaultFolder, defaultName);
        return modrinthSandboxAgent$handleNfd(outPath, filterList, defaultPath, true, false, false);
    }

    public static int modrinthSandboxAgent$handleNfdSave(PointerBuffer outPath, NFDSaveDialogArgs args) {
        String defaultPath = modrinthSandboxAgent$makeDefaultPathFromFolderAndName(args.defaultPathString(), args.defaultNameString());
        return modrinthSandboxAgent$handleNfd(outPath, args.filterList(), defaultPath, true, false, false);
    }

    public static int modrinthSandboxAgent$handleNfdFolder(PointerBuffer outPath, ByteBuffer defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, null, MemoryUtil.memUTF8Safe(defaultPath), false, false, true);
    }

    public static int modrinthSandboxAgent$handleNfdFolder(PointerBuffer outPath, CharSequence defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, null, defaultPath, false, false, true);
    }

    public static int modrinthSandboxAgent$handleNfdFolder(PointerBuffer outPath, NFDPickFolderArgs args) {
        return modrinthSandboxAgent$handleNfd(outPath, null, args.defaultPathString(), false, false, true);
    }

    public static int modrinthSandboxAgent$handleNfdFolderMultiple(PointerBuffer outPath, ByteBuffer defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, null, MemoryUtil.memUTF8Safe(defaultPath), false, true, true);
    }

    public static int modrinthSandboxAgent$handleNfdFolderMultiple(PointerBuffer outPath, CharSequence defaultPath) {
        return modrinthSandboxAgent$handleNfd(outPath, null, defaultPath, false, true, true);
    }

    public static int modrinthSandboxAgent$handleNfdFolderMultiple(PointerBuffer outPath, NFDPickFolderArgs args) {
        return modrinthSandboxAgent$handleNfd(outPath, null, args.defaultPathString(), false, true, true);
    }

}
