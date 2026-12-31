import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
} from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight, Hammer, House, LogOut, UsersRound } from "lucide-react";
import { useQuitGame } from "@/hooks/useQuitGame";
import {
  SaveChoice,
  SaveStatusLine,
  SaveToAccountItem,
  type MenuAccount,
  type MenuConflict,
} from "./SaveStatus";
import { MenuBackdrop, MenuFront, MenuStage } from "./MenuArt";
import "./hearthworks-menu.css";

type Hot = "start" | "together" | "save" | "quit" | null;

/**
 * Hearthworks' front screen. The world is already loaded behind it (HearthworksGame) and paused; Start / Continue
 * just lifts this screen away, so the game begins exactly as it always did. `onTogether` lifts it too and opens
 * the multiplayer panel. Quit is the game's only link out to /games.
 */
export function MainMenu({
  hasSave,
  account,
  conflict,
  onStart,
  onTogether,
}: {
  /** A saved town exists (or this visit already started one): the first entry reads Continue. */
  hasSave: boolean;
  account: MenuAccount;
  /** Set while this device and the account hold different towns; the game stays shut behind the choice. */
  conflict: MenuConflict | null;
  onStart: () => void;
  onTogether: () => void;
}) {
  const { t } = useTranslation("c-hearthworks");
  const quit = useQuitGame();
  const [hot, setHot] = useState<Hot>(null);
  const nav = useRef<HTMLUListElement>(null);
  const startRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    // Keyboard and mouse players land on the primary action; a touch screen would only get a stray focus ring.
    // (The action waits for the saves to be read, so this runs again once it is enabled.)
    if (account.loaded && window.matchMedia("(pointer: fine)").matches)
      startRef.current?.focus({
        preventScroll: true,
      });
  }, [account.loaded]);

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    // The world behind keeps window-level key handlers (camera pan, view toggle on Tab); the menu owns the keyboard.
    e.stopPropagation();
    const buttons = Array.from(
      nav.current?.querySelectorAll<HTMLButtonElement>("button") ?? [],
    );
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const go = (i: number) => {
      e.preventDefault();
      buttons[(i + buttons.length) % buttons.length]?.focus();
    };
    if (e.key === "ArrowDown" || e.key === "ArrowRight") go(at + 1);
    else if (e.key === "ArrowUp" || e.key === "ArrowLeft")
      go(at < 0 ? buttons.length - 1 : at - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(buttons.length - 1);
    else if (e.key === "Escape" && hasSave) {
      e.preventDefault();
      onStart();
    } else if (e.key === "Enter" && at < 0) {
      e.preventDefault();
      onStart();
    }
  };

  const item = (hotKey: Exclude<Hot, null>) => ({
    onPointerEnter: () => setHot(hotKey),
    onPointerLeave: () => setHot((h) => (h === hotKey ? null : h)),
    onFocus: () => setHot(hotKey),
    onBlur: () => setHot((h) => (h === hotKey ? null : h)),
  });

  return (
    // The container only forwards keys to the buttons it holds; it is not itself interactive.
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions
    <div
      className="hw-menu"
      data-hot={hot ?? undefined}
      onKeyDown={onKeyDown}
      onKeyUp={(e) => e.stopPropagation()}
    >
      <MenuBackdrop />

      <section
        className="app-screen hwm-screen"
        aria-label={t("menu-aria", {
          defaultValue: "Hearthworks main menu",
        })}
      >
        <div className="hwm-col">
          <header className="hwm-head">
            <img
              className="hwm-logo"
              src="/images/games/logos/hearthworks.webp"
              alt="Hearthworks"
              width={1024}
              height={265}
            />
            <p className="hwm-tag">
              {t("menu-tagline", {
                defaultValue: "Found a town. Plan it from above.",
              })}
            </p>
          </header>

          <nav
            className="hwm-navwrap"
            aria-label={t("menu-nav", {
              defaultValue: "Menu",
            })}
          >
            <ul className="hwm-nav" ref={nav}>
              <li>
                <button
                  ref={startRef}
                  type="button"
                  className="hwm-item hwm-item--primary"
                  onClick={onStart}
                  disabled={!account.loaded}
                  {...item("start")}
                >
                  <span className="hwm-item__badge" aria-hidden="true">
                    {hasSave ? <House size={20} /> : <Hammer size={20} />}
                  </span>
                  <span className="hwm-item__text">
                    <span className="hwm-item__label">
                      {hasSave
                        ? t("menu-continue", {
                            defaultValue: "Continue",
                          })
                        : t("menu-start", {
                            defaultValue: "Start building",
                          })}
                    </span>
                  </span>
                  <ChevronRight
                    className="hwm-item__go"
                    size={18}
                    aria-hidden="true"
                  />
                </button>
              </li>
              <li>
                <button
                  type="button"
                  className="hwm-item"
                  onClick={onTogether}
                  disabled={!account.loaded}
                  {...item("together")}
                >
                  <span className="hwm-item__badge" aria-hidden="true">
                    <UsersRound size={20} />
                  </span>
                  <span className="hwm-item__text">
                    <span className="hwm-item__label">
                      {t("mp-title", {
                        defaultValue: "Play together",
                      })}
                    </span>
                  </span>
                  <ChevronRight
                    className="hwm-item__go"
                    size={18}
                    aria-hidden="true"
                  />
                </button>
              </li>
              {account.status === "device" && hasSave && (
                <li>
                  <SaveToAccountItem
                    saving={account.saving}
                    onSave={account.onSave}
                    handlers={item("save")}
                  />
                </li>
              )}
              <li>
                <button
                  type="button"
                  className="hwm-item"
                  onClick={quit}
                  {...item("quit")}
                >
                  <span className="hwm-item__badge" aria-hidden="true">
                    <LogOut size={20} />
                  </span>
                  <span className="hwm-item__text">
                    <span className="hwm-item__label">
                      {t("quit", {
                        defaultValue: "Quit",
                      })}
                    </span>
                  </span>
                  <ChevronRight
                    className="hwm-item__go"
                    size={18}
                    aria-hidden="true"
                  />
                </button>
              </li>
            </ul>
            <SaveStatusLine status={account.status} />
          </nav>

          <p className="hwm-fig">
            {t("menu-fig", {
              defaultValue:
                "Fig. — Bird’s-eye view of a château and formal garden",
            })}
          </p>
        </div>

        <MenuStage />
      </section>

      <MenuFront />

      {conflict && <SaveChoice conflict={conflict} />}
    </div>
  );
}
