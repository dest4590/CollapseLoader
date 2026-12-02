export function getRoleBadge(
    role: string | null | undefined,
    t: (key: string) => string
) {
    if (!role) return null;

    const mapping: Record<string, { class: string; key: string }> = {
        user: { class: "badge badge-outline", key: "roles.user" },
        tester: { class: "badge badge-info", key: "roles.tester" },
        admin: { class: "badge badge-error", key: "roles.admin" },
        developer: { class: "badge badge-primary", key: "roles.developer" },
        owner: { class: "badge badge-error", key: "roles.owner" },
        moderator: { class: "badge badge-warning", key: "roles.moderator" },
        plus: { class: "badge badge-success", key: "roles.plus" },
    };

    const info = mapping[role.toLowerCase()] || {
        class: "badge badge-outline",
        key: `roles.${role.toLowerCase()}`,
    };
    return { text: t(info.key), className: info.class };
}

export default getRoleBadge;
