import { lazy } from 'react';
import { createFileRoute } from '@tanstack/react-router';
import { TriangleAlert } from 'lucide-react';
import { useTranslation } from "react-i18next";
import { useDiscordSdk } from '@/lib/discord-sdk';
import rmhboxCss from '@/components/rmhbox/rmhbox.css?url';
import washFontsCss from '@/app/fonts/app-wash.css?url';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

const RMHboxDiscordActivity = lazy(() =>
    import('@/components/rmhbox/RMHboxDiscordActivity').then(m => ({
        default: m.RMHboxDiscordActivity,
    }))
);

function DiscordRMHboxPage() {
    const { t } = useTranslation("r-discord");
    const discord = useDiscordSdk();
    const arrival = useArrival(discord.status !== 'loading');

    if (discord.status === 'loading') {
        return (
            <div className="min-h-dvh bg-[#1a1a2e] flex items-center justify-center">
                <div className="text-center">
                    <div aria-hidden="true" className="w-8 h-8 border-2 border-[#5865f2] border-t-transparent rounded-full animate-spin mx-auto mb-3" />
                    <p className="text-[#b5bac1] text-sm">{t("connecting-to-discord", { defaultValue: "Connecting to Discord..." })}</p>
                </div>
            </div>
        );
    }

    if (discord.status === 'error') {
        return (
            <div className={cn('min-h-dvh bg-[#1a1a2e] flex items-center justify-center p-4', arrival)}>
                <div className="text-center max-w-sm">
                    <TriangleAlert className="mx-auto mb-3 h-10 w-10 text-[#f23f43]" aria-hidden="true" />
                    <h2 className="text-white text-lg font-semibold mb-2">{t("connection-failed", { defaultValue: "Connection Failed" })}</h2>
                    <p className="text-[#b5bac1] text-sm mb-4">{discord.error}</p>
                    <p className="text-[#949ba4] text-xs">
                        {t("run-inside-discord-activity", { defaultValue: "Make sure you're running this inside a Discord Activity." })}
                    </p>
                </div>
            </div>
        );
    }

    return (
        <ArrivalSuspense
            fallback={
                <div className="min-h-dvh bg-[#1a1a2e] flex items-center justify-center">
                    <div role="status" className="text-[#b5bac1]">{t("loading-rmhbox-v2", { defaultValue: "Loading RMH Box..." })}</div>
                </div>
            }
        >
            <RMHboxDiscordActivity discord={discord.context} />
        </ArrivalSuspense>
    );
}

export const Route = createFileRoute('/discord/rmhbox')({
    head: () => ({
        meta: [{ title: 'RMH Box — RMH Studios' }, { name: 'description', content: 'RMH Box party games as a Discord Activity, for two to eight people in a voice channel.' }],
        links: [
            { rel: 'stylesheet', href: washFontsCss },
            { rel: 'stylesheet', href: rmhboxCss },
        ],
    }),
    component: DiscordRMHboxPage,
});
