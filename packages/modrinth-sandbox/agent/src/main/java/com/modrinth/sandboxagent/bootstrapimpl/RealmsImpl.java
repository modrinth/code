package com.modrinth.sandboxagent.bootstrapimpl;

public class RealmsImpl {

    public static String createUrl(String path, String query) {
        String url = SandboxApi.getOrInit().getBaseUrl() + "/sandboxrealms/" + path;
        if (query != null) {
            url += "?" + query;
        }
        return url;
    }

}
