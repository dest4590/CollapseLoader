import { invoke } from "@tauri-apps/api/core";

export interface Achievement {
    id: number;
    key: string;
    icon: string;
    hidden: boolean;
}

export interface UserAchievement {
    achievement: Achievement;
    unlockedAt: string;
}

const ALL_ACHIEVEMENTS: Achievement[] = [
    {
        id: 1,
        key: "FIRST_GAME",
        icon: "Rocket",
        hidden: false,
    },
    {
        id: 2,
        key: "PLAYED_1Hour",
        icon: "Clock",
        hidden: false,
    },
    {
        id: 3,
        key: "PLAYED_10Hours",
        icon: "Award",
        hidden: false,
    },
    {
        id: 4,
        key: "SECRET_FINDER",
        icon: "Search",
        hidden: true,
    },
    {
        id: 6,
        key: "FREQUENT_FLYER",
        icon: "Zap",
        hidden: false,
    },
    {
        id: 8,
        key: "BETA_TESTER",
        icon: "TestTube",
        hidden: false,
    },
    {
        id: 9,
        key: "COLLECTOR",
        icon: "Star",
        hidden: false,
    },
    {
        id: 10,
        key: "NIGHT_OWL",
        icon: "Moon",
        hidden: false,
    },
    {
        id: 11,
        key: "EARLY_BIRD",
        icon: "Sun",
        hidden: false,
    },
    {
        id: 12,
        key: "WEEKEND_WARRIOR",
        icon: "Calendar",
        hidden: false,
    },
    {
        id: 13,
        key: "CHAT_FIRST_MESSAGE",
        icon: "MessageSquare",
        hidden: false,
    },
    {
        id: 14,
        key: "THEME_CHANGER",
        icon: "Palette",
        hidden: false,
    },
    {
        id: 15,
        key: "NIGHT_SESSION",
        icon: "Coffee",
        hidden: true,
    },
    {
        id: 16,
        key: "SPEED_RUNNER",
        icon: "Timer",
        hidden: false,
    },
    {
        id: 17,
        key: "LOYAL_USER",
        icon: "Heart",
        hidden: false,
    },
    {
        id: 18,
        key: "MULTI_CLIENT",
        icon: "Layers",
        hidden: false,
    },
];

class AchievementService {
    async getAllAchievements(): Promise<Achievement[]> {
        return ALL_ACHIEVEMENTS;
    }

    async getUserAchievements(_userId?: number): Promise<UserAchievement[]> {
        const unlocked = await invoke<{ key: string; unlockedAt: string }[]>(
            "get_local_achievements"
        );
        return unlocked
            .map(({ key, unlockedAt }) => {
                const achievement = ALL_ACHIEVEMENTS.find(
                    (item) => item.key === key
                );
                if (!achievement) return null;
                return { achievement, unlockedAt };
            })
            .filter((ua): ua is UserAchievement => ua !== null);
    }
}

export const achievementService = new AchievementService();
