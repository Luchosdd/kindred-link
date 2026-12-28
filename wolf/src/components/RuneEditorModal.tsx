import { useState } from 'preact/hooks';
import type { RunePageSummary } from '../net/types';
import { assetUrl, catalog, dispatchCommand, pendingCommand } from '../store/session';
import {
  buildDefaultSelection,
  defaultPrimaryPerks,
  defaultSecondaryPerks,
  isValidRuneSelection,
  STAT_SHARD_ROWS,
  toggleSecondaryPerk,
} from '../utils/runes';

interface RuneEditorModalProps {
  page: RunePageSummary | null;
  canDelete: boolean;
  onClose: () => void;
}

export function RuneEditorModal({ page, canDelete, onClose }: RuneEditorModalProps) {
  const styles = catalog.value?.runeStyles ?? [];
  const fallbackPrimary = styles[0];
  const fallbackSub = styles[1] ?? styles[0];

  const initPrimary =
    styles.find((s) => s.id === page?.primaryStyleId) ?? fallbackPrimary;
  const initSub =
    styles.find((s) => s.id === page?.subStyleId && s.id !== initPrimary?.id) ??
    styles.find((s) => s.id !== initPrimary?.id) ??
    fallbackSub;

  const initPerks =
    page && page.selectedPerkIds.length === 9
      ? [...page.selectedPerkIds]
      : initPrimary && initSub
        ? buildDefaultSelection(initPrimary, initSub)
        : [0, 0, 0, 0, 0, 0, 5008, 5008, 5001];

  const [name, setName] = useState(page?.name ?? 'Wolf Runas');
  const [primaryId, setPrimaryId] = useState(initPrimary?.id ?? 0);
  const [subId, setSubId] = useState(initSub?.id ?? 0);
  const [perks, setPerks] = useState<number[]>(initPerks);

  if (styles.length < 2) {
    return (
      <div class="modal-backdrop" role="dialog" aria-modal="true" onClick={onClose}>
        <div class="modal-sheet" onClick={(e) => e.stopPropagation()}>
          <p class="section-title">Editor de runas</p>
          <p class="muted">Cargando árboles de runas desde Data Dragon…</p>
          <button class="btn btn-secondary" type="button" onClick={onClose}>
            Cerrar
          </button>
        </div>
      </div>
    );
  }

  const primaryStyle = styles.find((s) => s.id === primaryId) ?? styles[0];
  const subStyle =
    styles.find((s) => s.id === subId && s.id !== primaryStyle.id) ??
    styles.find((s) => s.id !== primaryStyle.id) ??
    styles[1];

  const busy = pendingCommand.value !== null;
  const valid = isValidRuneSelection(primaryStyle.id, subStyle.id, perks);

  const changePrimaryStyle = (nextStyleId: number) => {
    const nextPrimary = styles.find((s) => s.id === nextStyleId);
    if (!nextPrimary) return;
    let nextSub = subStyle;
    const nextPerks = [...perks];
    const [k, p1, p2, p3] = defaultPrimaryPerks(nextPrimary);
    nextPerks[0] = k;
    nextPerks[1] = p1;
    nextPerks[2] = p2;
    nextPerks[3] = p3;

    if (nextSub.id === nextPrimary.id) {
      nextSub = styles.find((s) => s.id !== nextPrimary.id) ?? nextSub;
      const [s1, s2] = defaultSecondaryPerks(nextSub);
      nextPerks[4] = s1;
      nextPerks[5] = s2;
      setSubId(nextSub.id);
    }

    setPrimaryId(nextPrimary.id);
    setPerks(nextPerks);
  };

  const changeSubStyle = (nextStyleId: number) => {
    const nextSub = styles.find((s) => s.id === nextStyleId && s.id !== primaryStyle.id);
    if (!nextSub) return;
    const [s1, s2] = defaultSecondaryPerks(nextSub);
    const nextPerks = [...perks];
    nextPerks[4] = s1;
    nextPerks[5] = s2;
    setSubId(nextSub.id);
    setPerks(nextPerks);
  };

  const setPrimarySlot = (slotIdx: number, perkId: number) => {
    const next = [...perks];
    next[slotIdx] = perkId;
    setPerks(next);
  };

  const pickSecondary = (perkId: number) => {
    const [s1, s2] = toggleSecondaryPerk(subStyle, [perks[4], perks[5]], perkId);
    const next = [...perks];
    next[4] = s1;
    next[5] = s2;
    setPerks(next);
  };

  const setShard = (rowIdx: number, shardId: number) => {
    const next = [...perks];
    next[6 + rowIdx] = shardId;
    setPerks(next);
  };

  const onSave = async () => {
    const ok = await dispatchCommand({
      type: 'saveRunePage',
      pageId: page ? page.id : null,
      name: name.trim() || 'Wolf Runas',
      primaryStyleId: primaryStyle.id,
      subStyleId: subStyle.id,
      selectedPerkIds: perks,
    });
    if (ok) onClose();
  };

  const onDelete = async () => {
    if (!page) return;
    const ok = await dispatchCommand({ type: 'deleteRunePage', pageId: page.id });
    if (ok) onClose();
  };

  return (
    <div class="modal-backdrop" role="dialog" aria-modal="true" onClick={onClose}>
      <div class="modal-sheet sheet-tall" onClick={(e) => e.stopPropagation()}>
        <div class="phase-banner">
          <p class="section-title">{page ? 'Editar página de runas' : 'Nueva página de runas'}</p>
          <button class="ghost-icon-btn" type="button" aria-label="Cerrar" onClick={onClose}>
            ✕
          </button>
        </div>

        <input
          class="text-input"
          type="text"
          maxLength={28}
          placeholder="Nombre de la página"
          value={name}
          onInput={(e) => setName((e.currentTarget as HTMLInputElement).value)}
        />

        <div class="rune-editor-scroll">
          {/* Rama primaria */}
          <div class="editor-block">
            <div class="kv-label">Rama primaria · {primaryStyle.name}</div>
            <div class="style-row">
              {styles.map((s) => (
                <button
                  key={s.id}
                  type="button"
                  class={`style-circle ${s.id === primaryStyle.id ? 'active' : ''}`}
                  title={s.name}
                  onClick={() => changePrimaryStyle(s.id)}
                >
                  <img src={assetUrl(s.icon)} alt={s.name} />
                </button>
              ))}
            </div>

            {primaryStyle.slots.map((slot, slotIdx) => (
              <div class={`perk-row ${slotIdx === 0 ? 'keystone-row' : ''}`} key={slotIdx}>
                {slot.map((perk) => {
                  const selected = perks[slotIdx] === perk.id;
                  return (
                    <button
                      key={perk.id}
                      type="button"
                      class={`perk-circle ${selected ? 'active' : ''} ${slotIdx === 0 ? 'keystone' : ''}`}
                      title={perk.name}
                      onClick={() => setPrimarySlot(slotIdx, perk.id)}
                    >
                      <img src={assetUrl(perk.icon)} alt={perk.name} />
                    </button>
                  );
                })}
              </div>
            ))}
          </div>

          {/* Rama secundaria */}
          <div class="editor-block">
            <div class="kv-label">Rama secundaria · {subStyle.name}</div>
            <div class="style-row four">
              {styles
                .filter((s) => s.id !== primaryStyle.id)
                .map((s) => (
                  <button
                    key={s.id}
                    type="button"
                    class={`style-circle ${s.id === subStyle.id ? 'active' : ''}`}
                    title={s.name}
                    onClick={() => changeSubStyle(s.id)}
                  >
                    <img src={assetUrl(s.icon)} alt={s.name} />
                  </button>
                ))}
            </div>

            {subStyle.slots.slice(1, 4).map((slot, idx) => (
              <div class="perk-row" key={idx}>
                {slot.map((perk) => {
                  const selected = perks[4] === perk.id || perks[5] === perk.id;
                  return (
                    <button
                      key={perk.id}
                      type="button"
                      class={`perk-circle ${selected ? 'active' : ''}`}
                      title={perk.name}
                      onClick={() => pickSecondary(perk.id)}
                    >
                      <img src={assetUrl(perk.icon)} alt={perk.name} />
                    </button>
                  );
                })}
              </div>
            ))}
          </div>

          {/* Fragmentos de estadísticas */}
          <div class="editor-block">
            <div class="kv-label">Fragmentos</div>
            {STAT_SHARD_ROWS.map((row, rowIdx) => (
              <div class="shard-row" key={row.title}>
                {row.options.map((opt) => {
                  const selected = perks[6 + rowIdx] === opt.id;
                  return (
                    <button
                      key={`${rowIdx}-${opt.id}`}
                      type="button"
                      class={`shard-chip ${selected ? 'active' : ''}`}
                      title={opt.label}
                      onClick={() => setShard(rowIdx, opt.id)}
                    >
                      {opt.short}
                    </button>
                  );
                })}
              </div>
            ))}
          </div>
        </div>

        <div class="editor-footer">
          {page && canDelete && (
            <button
              class="btn btn-danger btn-sm"
              type="button"
              disabled={busy}
              onClick={() => void onDelete()}
            >
              Eliminar
            </button>
          )}
          <button
            class="btn btn-ivory cta-btn"
            type="button"
            disabled={busy || !valid}
            onClick={() => void onSave()}
          >
            {pendingCommand.value === 'saveRunePage' ? 'Guardando…' : 'Guardar runas'}
          </button>
        </div>
      </div>
    </div>
  );
}
