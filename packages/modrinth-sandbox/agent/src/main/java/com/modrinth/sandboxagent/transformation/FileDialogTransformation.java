package com.modrinth.sandboxagent.transformation;

import com.modrinth.sandboxagent.lwjglimpl.NFDFileDialog;
import com.modrinth.sandboxagent.lwjglimpl.SDLFileDialog;
import com.modrinth.sandboxagent.lwjglimpl.TinyFileDialog;
import com.modrinth.sandboxagent.transformer.TransformerMap;

public class FileDialogTransformation {

    public static void register(TransformerMap transformerMap) {
        // SDL
        String sdl = "org/lwjgl/sdl/SDLDialog";
        transformerMap.mergeFrom(sdl, SDLFileDialog.class);
        Transformation.registerOverwrite(transformerMap, sdl, "nSDL_ShowOpenFileDialog", "(JJJJIJZ)V", null, "modrinthSandboxAgent$handleSdlOpen");
        Transformation.registerOverwrite(transformerMap, sdl, "nSDL_ShowSaveFileDialog", "(JJJJIJ)V", null, "modrinthSandboxAgent$handleSdlSave");
        Transformation.registerOverwrite(transformerMap, sdl, "nSDL_ShowOpenFolderDialog", "(JJJJZ)V", null, "modrinthSandboxAgent$handleSdlFolder");
        Transformation.registerOverwrite(transformerMap, sdl, "nSDL_ShowFileDialogWithProperties", "(IJJI)V", null, "modrinthSandboxAgent$handleSdlWithProperties");

        // NFD (Native File Dialogs)
        String nfd = "org/lwjgl/util/nfd/NativeFileDialog";
        String pointerBuffer = "Lorg/lwjgl/PointerBuffer;";
        String filterList = "Lorg/lwjgl/util/nfd/NFDFilterItem$Buffer;";
        String byteBuffer = "Ljava/nio/ByteBuffer;";
        String charSequence = "Ljava/lang/CharSequence;";
        String pathSetEnum = "Lorg/lwjgl/util/nfd/NFDPathSetEnum;";

        transformerMap.mergeFrom(nfd, NFDFileDialog.class);
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_FreePath", "(" + byteBuffer + ")V", null, "modrinthSandboxAgent$handleNfdFreeBuffer");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_FreePath", "(J)V", null, "modrinthSandboxAgent$handleNfdFreeLong");

        Transformation.registerOverwrite(transformerMap, nfd, "NFD_OpenDialog", "(" + pointerBuffer + filterList + byteBuffer + ")I", null, "modrinthSandboxAgent$handleNfdOpen");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_OpenDialog", "(" + pointerBuffer + filterList + charSequence + ")I", null, "modrinthSandboxAgent$handleNfdOpen");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_OpenDialog_With", "(" + pointerBuffer + "Lorg/lwjgl/util/nfd/NFDOpenDialogArgs;)I", null, "modrinthSandboxAgent$handleNfdOpen");

        Transformation.registerOverwrite(transformerMap, nfd, "NFD_OpenDialogMultiple", "(" + pointerBuffer + filterList + byteBuffer + ")I", null, "modrinthSandboxAgent$handleNfdOpenMultiple");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_OpenDialogMultiple", "(" + pointerBuffer + filterList + charSequence + ")I", null, "modrinthSandboxAgent$handleNfdOpenMultiple");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_OpenDialogMultiple_With", "(" + pointerBuffer + "Lorg/lwjgl/util/nfd/NFDOpenDialogArgs;)I", null, "modrinthSandboxAgent$handleNfdOpenMultiple");

        Transformation.registerOverwrite(transformerMap, nfd, "NFD_SaveDialog", "(" + pointerBuffer + filterList + byteBuffer + byteBuffer + ")I", null, "modrinthSandboxAgent$handleNfdSave");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_SaveDialog", "(" + pointerBuffer + filterList + charSequence + charSequence + ")I", null, "modrinthSandboxAgent$handleNfdSave");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_SaveDialog_With", "(" + pointerBuffer + "Lorg/lwjgl/util/nfd/NFDSaveDialogArgs;)I", null, "modrinthSandboxAgent$handleNfdSave");

        Transformation.registerOverwrite(transformerMap, nfd, "NFD_PickFolder", "(" + pointerBuffer + byteBuffer + ")I", null, "modrinthSandboxAgent$handleNfdFolder");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_PickFolder", "(" + pointerBuffer + charSequence + ")I", null, "modrinthSandboxAgent$handleNfdFolder");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_PickFolder_With", "(" + pointerBuffer + "Lorg/lwjgl/util/nfd/NFDPickFolderArgs;)I", null, "modrinthSandboxAgent$handleNfdFolder");

        Transformation.registerOverwrite(transformerMap, nfd, "NFD_PickFolderMultiple", "(" + pointerBuffer + byteBuffer + ")I", null, "modrinthSandboxAgent$handleNfdFolderMultiple");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_PickFolderMultiple", "(" + pointerBuffer + charSequence + ")I", null, "modrinthSandboxAgent$handleNfdFolderMultiple");
        Transformation.registerOverwrite(transformerMap, nfd, "NFD_PickFolderMultiple_With", "(" + pointerBuffer + "Lorg/lwjgl/util/nfd/NFDPickFolderArgs;)I", null, "modrinthSandboxAgent$handleNfdFolderMultiple");

        // NFD path sets, returned by the "Multiple" dialogs
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_GetCount", "(JLjava/nio/IntBuffer;)I", null, "modrinthSandboxAgent$handlePathSetGetCount");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_GetCount", "(J[I)I", null, "modrinthSandboxAgent$handlePathSetGetCount");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_GetPath", "(JI" + pointerBuffer + ")I", null, "modrinthSandboxAgent$handlePathSetGetPath");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_GetEnum", "(J" + pathSetEnum + ")I", null, "modrinthSandboxAgent$handlePathSetGetEnum");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_EnumNext", "(" + pathSetEnum + pointerBuffer + ")I", null, "modrinthSandboxAgent$handlePathSetEnumNext");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_FreePath", "(" + byteBuffer + ")V", null, "modrinthSandboxAgent$handleNfdFreeBuffer");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_FreePath", "(J)V", null, "modrinthSandboxAgent$handleNfdFreeLong");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_FreeEnum", "(" + pathSetEnum + ")V", null, "modrinthSandboxAgent$handlePathSetFreeEnum");
        Transformation.registerOverwriteConditional(transformerMap, nfd, "NFD_PathSet_Free", "(J)V", null, "modrinthSandboxAgent$handlePathSetFree");

        // TFD (Tiny File Dialogs)
        String tfd = "org/lwjgl/util/tinyfd/TinyFileDialogs";
        String string = "Ljava/lang/String;";

        transformerMap.mergeFrom(tfd, TinyFileDialog.class);
        Transformation.registerOverwrite(transformerMap, tfd, "tinyfd_openFileDialog", "(" + byteBuffer + byteBuffer + pointerBuffer + byteBuffer + "Z)" + string, null, "modrinthSandboxAgent$handleTinyfdOpen");
        Transformation.registerOverwrite(transformerMap, tfd, "tinyfd_openFileDialog", "(" + charSequence + charSequence + pointerBuffer + charSequence + "Z)" + string, null, "modrinthSandboxAgent$handleTinyfdOpen");
        Transformation.registerOverwrite(transformerMap, tfd, "tinyfd_saveFileDialog", "(" + byteBuffer + byteBuffer + pointerBuffer + byteBuffer + ")" + string, null, "modrinthSandboxAgent$handleTinyfdSave");
        Transformation.registerOverwrite(transformerMap, tfd, "tinyfd_saveFileDialog", "(" + charSequence + charSequence + pointerBuffer + charSequence + ")" + string, null, "modrinthSandboxAgent$handleTinyfdSave");
        Transformation.registerOverwrite(transformerMap, tfd, "tinyfd_selectFolderDialog", "(" + byteBuffer + byteBuffer + ")" + string, null, "modrinthSandboxAgent$handleTinyfdFolder");
        Transformation.registerOverwrite(transformerMap, tfd, "tinyfd_selectFolderDialog", "(" + charSequence + charSequence + ")" + string, null, "modrinthSandboxAgent$handleTinyfdFolder");
    }

}
