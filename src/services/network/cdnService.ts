import { invoke } from "@tauri-apps/api/core";

let cdnPromise: Promise<string> | null = null;
let cachedCdnUrl = "";

export const getCdnUrl = (): Promise<string> => {
    if (cdnPromise) return cdnPromise;

    cdnPromise = invoke<string>("get_cdn_url")
        .then((url) => {
            cachedCdnUrl = url;
            return url;
        })
        .catch((error) => {
            cdnPromise = null;
            throw error;
        });

    return cdnPromise;
};

export const getCachedCdnUrl = (): string => cachedCdnUrl;
