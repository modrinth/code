package com.modrinth.sandboxagent.bootstrapimpl;

import java.util.List;

public final class FakeNFDPathSetCursor {
    public final List<String> paths;
    public int next = 0;

    public FakeNFDPathSetCursor(List<String> paths) {
        this.paths = paths;
    }
}
