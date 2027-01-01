package com.modrinth.sandboxagent.bootstrapimpl;

public class AuthImpl {

    public static String modifyConstantUrl(String url) {
        url = replaceFromProperty(url, "https://authserver.mojang.com/", "minecraft.api.auth.host");
        url = replaceFromProperty(url, "https://api.mojang.com/", "minecraft.api.account.host");
        url = replaceFromProperty(url, "https://sessionserver.mojang.com/", "minecraft.api.session.host");
        url = replaceFromProperty(url, "https://api.minecraftservices.com/", "minecraft.api.services.host");

        return url;
    }

    private static String replaceFromProperty(String url, String baseUrl, String property) {
        if (url.startsWith(baseUrl)) {
            String customAuthHost = System.getProperty(property);
            if (customAuthHost != null) {
                if (!customAuthHost.endsWith("/")) {
                    customAuthHost += "/";
                }
                return customAuthHost + url.substring(baseUrl.length());
            }
        }
        return url;
    }

}
