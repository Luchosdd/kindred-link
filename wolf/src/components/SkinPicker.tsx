import { useEffect, useState } from 'preact/hooks';
import type { SkinOption } from '../net/types';
import {
  assetUrl,
  catalog,
  dispatchCommand,
  fetchChampSelectSkins,
  pendingCommand,
} from '../store/session';
import { pickRandomSkinId } from '../utils/champions';

interface SkinPickerProps {
  championId: number;
  selectedSkinId: number;
}

export function SkinPicker({ championId, selectedSkinId }: SkinPickerProps) {
  const [skins, setSkins] = useState<SkinOption[]>([]);
  const [loading, setLoading] = useState(false);

  const champ = catalog.value?.champions.find((c) => c.key === championId) ?? null;

  useEffect(() => {
    if (!championId || championId <= 0) {
      setSkins([]);
      return;
    }
    let cancelled = false;
    setLoading(true);
    fetchChampSelectSkins()
      .then((res) => {
        if (!cancelled) {
          setSkins(res.skins);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setSkins([]);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [championId]);

  if (!championId || (!loading && skins.length <= 1 && !skins[0]?.chromas.length)) {
    return null;
  }

  const busy = pendingCommand.value !== null;
  const activeSkin =
    skins.find(
      (s) => s.id === selectedSkinId || s.chromas.some((c) => c.id === selectedSkinId),
    ) ?? skins[0];

  const selectSkin = (skinId: number) => {
    if (skinId === selectedSkinId || busy) return;
    void dispatchCommand({ type: 'setSkin', skinId }, { expectedPhase: 'ChampSelect' });
  };

  const totalOwnedOptions = skins.reduce((acc, s) => acc + 1 + s.chromas.length, 0);
  const canRandomize = totalOwnedOptions > 1;
  const selectRandomSkin = () => {
    const picked = pickRandomSkinId(skins, selectedSkinId);
    if (picked !== null) {
      selectSkin(picked);
    }
  };

  return (
    <section class="section-block">
      <p class="section-title">Aspecto y chromas</p>
      {loading && skins.length === 0 ? (
        <p class="muted">Cargando aspectos…</p>
      ) : (
        <div class="card skin-card-wrap">
          <div class="skin-strip">
            {canRandomize && (
              <button
                type="button"
                class="skin-card skin-card-random"
                disabled={busy}
                onClick={selectRandomSkin}
                aria-label="Elegir aspecto o chroma aleatorio"
              >
                <div class="skin-thumb-wrap skin-random-thumb">
                  <span class="skin-random-icon" aria-hidden="true">🎲</span>
                </div>
                <span class="skin-name">Aleatorio</span>
              </button>
            )}
            {skins.map((skin) => {
              const isSelected = activeSkin?.id === skin.id;
              const thumb = champ
                ? assetUrl(`img/champion/loading/${champ.id}_${skin.skinNum}.jpg`)
                : null;
              return (
                <button
                  key={skin.id}
                  type="button"
                  class={`skin-card ${isSelected ? 'active' : ''}`}
                  disabled={busy}
                  onClick={() => selectSkin(skin.id)}
                >
                  <div class="skin-thumb-wrap">
                    {thumb ? (
                      <img src={thumb} alt={skin.name} loading="lazy" />
                    ) : (
                      <span class="muted">✦</span>
                    )}
                  </div>
                  <span class="skin-name">{skin.isBase ? 'Clásico' : skin.name}</span>
                </button>
              );
            })}
          </div>

          {activeSkin && activeSkin.chromas.length > 0 && (
            <div class="chroma-section">
              <span class="kv-label">Chromas</span>
              <div class="chroma-row">
                <button
                  type="button"
                  class={`chroma-dot base ${selectedSkinId === activeSkin.id ? 'active' : ''}`}
                  title="Color base"
                  disabled={busy}
                  onClick={() => selectSkin(activeSkin.id)}
                />
                {activeSkin.chromas.map((chroma) => {
                  const color = chroma.colors[0] ?? '#7c4dff';
                  const color2 = chroma.colors[1] ?? color;
                  const active = selectedSkinId === chroma.id;
                  return (
                    <button
                      key={chroma.id}
                      type="button"
                      class={`chroma-dot ${active ? 'active' : ''}`}
                      title={chroma.name}
                      style={`background: linear-gradient(135deg, ${color} 50%, ${color2} 50%)`}
                      disabled={busy}
                      onClick={() => selectSkin(chroma.id)}
                    />
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
