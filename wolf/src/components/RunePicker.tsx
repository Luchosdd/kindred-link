import { useEffect, useState } from 'preact/hooks';
import type { FlashSlot, RecommendedRunePage, RunePageSummary } from '../net/types';
import {
  assetUrl,
  catalog,
  dispatchCommand,
  fetchRecommendedRunes,
  kindredState,
  pendingCommand,
  updateFlashSlot,
} from '../store/session';
import { orderRecommendedSpells } from '../utils/champions';
import { findPerkById } from '../utils/runes';
import { RuneEditorModal } from './RuneEditorModal';

interface RunePickerProps {
  championId?: number;
  position?: string;
  isAram?: boolean;
}

export function RunePicker({ championId = 0, position = '', isAram = false }: RunePickerProps) {
  const [expanded, setExpanded] = useState(false);
  const [editorPage, setEditorPage] = useState<RunePageSummary | null | undefined>(undefined);
  const [recommended, setRecommended] = useState<RecommendedRunePage[]>([]);
  const [loadingRec, setLoadingRec] = useState(false);
  const [includeSpells, setIncludeSpells] = useState(true);

  const state = kindredState.value;
  const runes = state?.runes;
  const styles = catalog.value?.runeStyles ?? [];
  const spells = catalog.value?.spells ?? [];
  const inChampSelect = state?.phase === 'ChampSelect';
  const flashSlot: FlashSlot = state?.flashSlot ?? 'auto';
  const localPlayer = state?.champSelect?.myTeam.find((p) => p.isLocalPlayer) ?? null;
  const currentSpells = localPlayer
    ? { spell1Id: localPlayer.spell1Id, spell2Id: localPlayer.spell2Id }
    : null;
  const hasRecSpells = recommended.some((r) => r.summonerSpellIds.length === 2);

  useEffect(() => {
    if (!championId || championId <= 0 || !state?.lcuConnected) {
      setRecommended([]);
      return;
    }
    let cancelled = false;
    setLoadingRec(true);
    fetchRecommendedRunes(championId, position, isAram ? 12 : 11)
      .then((pages) => {
        if (!cancelled) {
          setRecommended(pages.slice(0, 3));
        }
      })
      .catch(() => {
        if (!cancelled) {
          setRecommended([]);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoadingRec(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [championId, position, isAram, state?.lcuConnected]);

  const busy = pendingCommand.value !== null;
  const activePage =
    runes?.pages.find((p) => p.id === runes.currentPageId) ?? runes?.pages[0] ?? null;
  const activeStyle = activePage
    ? styles.find((s) => s.id === activePage.primaryStyleId)
    : null;
  const activeKeystone =
    activePage && activePage.selectedPerkIds[0]
      ? findPerkById(styles, activePage.selectedPerkIds[0])
      : null;
  const canSwitch = (runes?.pages.length ?? 0) > 1;
  const editablePagesCount = runes?.pages.filter((p) => p.isEditable).length ?? 0;

  return (
    <section class="section-block">
      <div class="rune-header-row">
        <p class="section-title">Runas</p>
        <div class="rune-header-actions">
          {activePage?.isEditable && (
            <button
              type="button"
              class="mini-pill-btn"
              disabled={busy}
              onClick={() => setEditorPage(activePage)}
            >
              Editar
            </button>
          )}
          <button
            type="button"
            class="mini-pill-btn"
            disabled={busy}
            onClick={() => setEditorPage(null)}
          >
            + Nueva
          </button>
        </div>
      </div>

      {activePage ? (
        <button
          type="button"
          class="rune-summary-card"
          onClick={() => {
            if (canSwitch) setExpanded((v) => !v);
          }}
          aria-expanded={canSwitch ? expanded : undefined}
        >
          <div class="rune-icon-wrap">
            {activeKeystone?.icon ? (
              <img src={assetUrl(activeKeystone.icon)} alt={activeKeystone.name} />
            ) : activeStyle?.icon ? (
              <img src={assetUrl(activeStyle.icon)} alt={activeStyle.name} />
            ) : (
              <span>✦</span>
            )}
          </div>
          <div class="rune-meta">
            <div class="rune-name">{activePage.name}</div>
            <div class="rune-sub">
              {activeStyle?.name ?? 'Página'}
              {canSwitch ? (expanded ? ' · Ocultar' : ' · Cambiar') : ''}
            </div>
          </div>
          <span class="active-indicator">
            <span class="active-dot" />
            Activa
          </span>
        </button>
      ) : (
        <div class="rune-summary-card">
          <span class="muted">Todavía no tenés páginas creadas. Tocá «+ Nueva».</span>
        </div>
      )}

      {expanded && canSwitch && runes && (
        <div class="rune-dropdown">
          {runes.pages.map((page) => {
            const isCurrent = page.id === runes.currentPageId;
            const style = styles.find((s) => s.id === page.primaryStyleId);
            return (
              <button
                key={page.id}
                type="button"
                class={`rune-option ${isCurrent ? 'current' : ''}`}
                disabled={busy}
                onClick={() => {
                  if (!isCurrent) {
                    void dispatchCommand({ type: 'setRunePage', pageId: page.id });
                  }
                  setExpanded(false);
                }}
              >
                <div class="rune-icon-wrap small">
                  {style?.icon ? (
                    <img src={assetUrl(style.icon)} alt={style.name} />
                  ) : (
                    <span>✦</span>
                  )}
                </div>
                <div class="rune-meta">
                  <div class="rune-name">{page.name}</div>
                  <div class="rune-sub">{style?.name ?? 'Página'}</div>
                </div>
                {isCurrent && (
                  <span class="active-indicator">
                    <span class="active-dot" />
                  </span>
                )}
              </button>
            );
          })}
        </div>
      )}

      {/* Páginas recomendadas del cliente (~3 más populares para el campeón) */}
      {championId > 0 && (loadingRec || recommended.length > 0) && (
        <div class="rec-runes-block">
          <div class="rune-header-row">
            <span class="kv-label">Recomendadas por el cliente</span>
            {inChampSelect && hasRecSpells && (
              <button
                type="button"
                class={`mini-pill-btn ${includeSpells ? 'on' : ''}`}
                onClick={() => setIncludeSpells((v) => !v)}
              >
                Hechizos: {includeSpells ? 'Sí' : 'No'}
              </button>
            )}
          </div>

          {inChampSelect && includeSpells && hasRecSpells && (
            <div class="flash-pref-row">
              <span class="kv-label">Destello (Flash)</span>
              <div class="segmented-control" role="group" aria-label="Tecla de Destello">
                {(['auto', 'd', 'f'] as const).map((opt) => (
                  <button
                    key={opt}
                    type="button"
                    class={`segmented-btn ${flashSlot === opt ? 'active' : ''}`}
                    aria-pressed={flashSlot === opt}
                    onClick={() => void updateFlashSlot(opt)}
                  >
                    {opt === 'auto' ? 'Auto' : opt.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>
          )}

          {loadingRec && recommended.length === 0 ? (
            <p class="muted">Cargando sugerencias…</p>
          ) : (
            <div class="rec-runes-list">
              {recommended.map((rec, idx) => {
                const keystone = findPerkById(styles, rec.selectedPerkIds[0]);
                const pStyle = styles.find((s) => s.id === rec.primaryStyleId);
                const sStyle = styles.find((s) => s.id === rec.subStyleId);
                const orderedSpellIds = orderRecommendedSpells(
                  rec.summonerSpellIds,
                  flashSlot,
                  currentSpells,
                );
                const recSpells = orderedSpellIds
                  .map((id) => spells.find((sp) => sp.key === id))
                  .filter((sp): sp is NonNullable<typeof sp> => Boolean(sp));

                return (
                  <button
                    key={`${rec.title}-${idx}`}
                    type="button"
                    class="rec-rune-card"
                    disabled={busy}
                    onClick={() =>
                      void dispatchCommand({
                        type: 'applyRecommendedPage',
                        name: rec.title,
                        primaryStyleId: rec.primaryStyleId,
                        subStyleId: rec.subStyleId,
                        selectedPerkIds: rec.selectedPerkIds,
                        summonerSpellIds:
                          includeSpells && orderedSpellIds.length === 2
                            ? orderedSpellIds
                            : null,
                      })
                    }
                  >
                    <div class="rune-icon-wrap">
                      {keystone?.icon ? (
                        <img src={assetUrl(keystone.icon)} alt={keystone.name} />
                      ) : pStyle?.icon ? (
                        <img src={assetUrl(pStyle.icon)} alt={pStyle.name} />
                      ) : (
                        <span>✦</span>
                      )}
                    </div>
                    <div class="rune-meta">
                      <div class="rune-name">{keystone?.name ?? rec.title}</div>
                      <div class="rune-sub">
                        {pStyle?.name ?? '—'} · {sStyle?.name ?? '—'}
                      </div>
                    </div>
                    {recSpells.length > 0 && (
                      <div class="rec-spells">
                        {recSpells.map((sp) => (
                          <img key={sp.key} src={assetUrl(sp.image)} alt={sp.name} />
                        ))}
                      </div>
                    )}
                  </button>
                );
              })}
            </div>
          )}
        </div>
      )}

      {editorPage !== undefined && (
        <RuneEditorModal
          page={editorPage}
          canDelete={editablePagesCount > 1}
          onClose={() => setEditorPage(undefined)}
        />
      )}
    </section>
  );
}
