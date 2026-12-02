import { supabase } from "@services/chat/supabaseClient";

const VALID_ROLES = [
    "OWNER",
    "DEVELOPER",
    "ADMIN",
    "TESTER",
    "PLUS",
    "USER",
    "LOCAL_USER",
];

export async function fetchRoleForToken(
    token: string | null
): Promise<string | null> {
    if (!token) return null;

    try {
        const { data, error } = await supabase
            .from("chat_roles")
            .select("role")
            .eq("user_id", token)
            .maybeSingle();

        if (error || !data?.role) return null;

        const normalized = String(data.role).trim().toUpperCase();
        return VALID_ROLES.includes(normalized) ? normalized : null;
    } catch {
        return null;
    }
}
