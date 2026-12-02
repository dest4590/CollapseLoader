interface LocalStats {
    totalLaunches: number;
    totalPlaytimeMinutes: number;
    firstLaunchDate: string | null;
    lastLaunchDate: string | null;
    clientStats: Record<string, { launches: number; playtimeMinutes: number }>;
}

class LocalTrackerService {
    private storageKey = "local_user_stats";
    private stats: LocalStats;
    private playtimeTimer: ReturnType<typeof setInterval> | null = null;

    constructor() {
        const stored = localStorage.getItem(this.storageKey);
        this.stats = stored
            ? JSON.parse(stored)
            : {
                  totalLaunches: 0,
                  totalPlaytimeMinutes: 0,
                  firstLaunchDate: null,
                  lastLaunchDate: null,
                  clientStats: {},
              };
    }

    private save() {
        localStorage.setItem(this.storageKey, JSON.stringify(this.stats));
    }

    trackLaunch(clientName: string) {
        this.stats.totalLaunches++;
        this.stats.lastLaunchDate = new Date().toISOString();
        if (!this.stats.firstLaunchDate) {
            this.stats.firstLaunchDate = this.stats.lastLaunchDate;
        }

        if (!this.stats.clientStats[clientName]) {
            this.stats.clientStats[clientName] = {
                launches: 0,
                playtimeMinutes: 0,
            };
        }
        this.stats.clientStats[clientName].launches++;

        this.save();
    }

    startPlaytimeTracking(clientName: string) {
        if (this.playtimeTimer) clearInterval(this.playtimeTimer);

        this.playtimeTimer = setInterval(() => {
            this.stats.totalPlaytimeMinutes += 1;
            if (this.stats.clientStats[clientName]) {
                this.stats.clientStats[clientName].playtimeMinutes += 1;
            }
            this.save();
        }, 60000);
    }

    stopPlaytimeTracking() {
        if (this.playtimeTimer) {
            clearInterval(this.playtimeTimer);
            this.playtimeTimer = null;
        }
    }

    getStats() {
        return this.stats;
    }
}

export const localTrackerService = new LocalTrackerService();
