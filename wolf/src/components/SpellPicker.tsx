import { useState } from 'preact/hooks';
import { assetUrl, catalog } from '../store/session';
import { filterStandardSpells } from '../utils/champions';

interface SpellPickerProps {
  spell1Id: number;
  spell2Id: number;
  isAram?: boolean;
  disabled?: boolean;
  onChange: (nextSpell1: number, nextSpell2: number) => void;
}

export function SpellPicker({
  spell1Id,
  spell2Id,
  isAram = false,
  disabled = false,
  onChange,
}: SpellPickerProps) {
  const [editingSlot, setEditingSlot] = useState<1 | 2 | null>(null);
  const allSpells = catalog.value?.spells ?? [];
  const available = filterStandardSpells(allSpells, isAram);
  const findSpell = (id: number) => allSpells.find((s) => s.key === id) ?? null;

  const s1 = findSpell(spell1Id);
  const s2 = findSpell(spell2Id);

  const pickSpell = (chosenId: number) => {
    if (editingSlot === 1) {
      if (chosenId === spell2Id) {
        onChange(spell2Id, spell1Id);
      } else {
        onChange(chosenId, spell2Id);
      }
    } else if (editingSlot === 2) {
      if (chosenId === spell1Id) {
        onChange(spell2Id, spell1Id);
      } else {
        onChange(spell1Id, chosenId);
      }
    }
    setEditingSlot(null);
  };

  return (
    <div class="spell-picker">
      <div class="spell-slots">
        <button
          type="button"
          class={`spell-slot-btn ${editingSlot === 1 ? 'active' : ''}`}
          disabled={disabled}
          onClick={() => setEditingSlot((prev) => (prev === 1 ? null : 1))}
        >
          <span class="spell-key">D</span>
          {s1 ? (
            <img class="spell-img" src={assetUrl(s1.image)} alt={s1.name} />
          ) : (
            <span class="spell-empty">?</span>
          )}
          <span class="spell-label">{s1?.name ?? 'Hechizo 1'}</span>
        </button>

        <button
          type="button"
          class="spell-swap-btn"
          aria-label="Intercambiar hechizos D y F"
          title="Intercambiar D y F"
          disabled={disabled || (spell1Id <= 0 && spell2Id <= 0) || spell1Id === spell2Id}
          onClick={() => {
            setEditingSlot(null);
            onChange(spell2Id, spell1Id);
          }}
        >
          ⇄
        </button>

        <button
          type="button"
          class={`spell-slot-btn ${editingSlot === 2 ? 'active' : ''}`}
          disabled={disabled}
          onClick={() => setEditingSlot((prev) => (prev === 2 ? null : 2))}
        >
          <span class="spell-key">F</span>
          {s2 ? (
            <img class="spell-img" src={assetUrl(s2.image)} alt={s2.name} />
          ) : (
            <span class="spell-empty">?</span>
          )}
          <span class="spell-label">{s2?.name ?? 'Hechizo 2'}</span>
        </button>
      </div>

      {editingSlot !== null && (
        <div class="spell-grid">
          {available.map((spell) => {
            const isCurrent =
              (editingSlot === 1 && spell.key === spell1Id) ||
              (editingSlot === 2 && spell.key === spell2Id);
            return (
              <button
                key={spell.key}
                type="button"
                class={`spell-option ${isCurrent ? 'selected' : ''}`}
                disabled={disabled}
                onClick={() => pickSpell(spell.key)}
              >
                <img class="spell-img" src={assetUrl(spell.image)} alt={spell.name} />
                <span>{spell.name}</span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
