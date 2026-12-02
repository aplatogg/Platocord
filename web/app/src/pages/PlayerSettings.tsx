import { Bug, ChartColumn, Infinity as Loop, Music, RotateCcw, SlidersHorizontal, Sparkles, Waves } from 'lucide-react';
import { AUTOMIX_BARS } from '@/playback/automix/choices';
import { usePlayerOptions } from '@/playback/playerOptions';
import { useAutomixDownload } from '@/state/automixDownload';
import { EQ_BANDS, EQ_PRESETS, useEqualizer, type EqPresetId } from '@/state/equalizer';
import { CROSSFADE_CHOICES, usePlayer } from '@/state/player';
import { isDesktopApp } from './DesktopSettings';
import { QueueSettings } from './QueueSettings';
import { ButtonRow, ChoiceRow, Group, Toggle } from './SettingsRows';
import { settingsUi } from './settingsStyles';

const AUTOMIX_NOTE =
  'Automix finds each song’s tempo, key and phrases, then blends on the beat: the next song is time-stretched to match, and the bass swaps over halfway. Where it can, it loops a few instrumental bars of each song and ramps the tempo between them. Songs it can’t read in time play to the end and crossfade. Based on AutoMix by David Finnegan (AGPL-3.0).';

/** Playback (SettingsSheet.kt PLAYBACK): AutoPlay, and how one song gives way to the next. */
export function PlaybackSettings() {
  const autoplay = usePlayer((s) => s.autoplay);
  const crossfadeSec = usePlayer((s) => s.crossfadeSec);
  const automix = usePlayer((s) => s.automix);
  const automixBars = usePlayer((s) => s.automixBars);
  const modelProgress = useAutomixDownload((s) => s.progress);
  const { setAutoplay, setCrossfade, setAutomix, setAutomixBars } = usePlayer.getState();
  const footerText = modelProgress
    ? modelProgress.percent !== null
      ? `Downloading AutoMix model… ${modelProgress.percent}%`
      : 'Downloading AutoMix model…'
    : automix
      ? AUTOMIX_NOTE
      : undefined;
  return (
    <>
      <Group header="Playback" footer={footerText}>
        <Toggle
          icon={Loop}
          label="AutoPlay"
          detail="When the queue ends, keep playing similar music."
          keywords={['radio', 'similar', 'queue']}
          checked={autoplay}
          onChange={setAutoplay}
        />
        <ChoiceRow<number | 'automix'>
          icon={Waves}
          title="Crossfade"
          keywords={['fade', 'gapless', 'automix', 'blend']}
          options={[
            ...CROSSFADE_CHOICES.map((seconds) => ({ value: seconds, label: seconds === 0 ? 'Off' : `${seconds}s` })),
            { value: 'automix', label: 'Automix' },
          ]}
          value={automix ? 'automix' : crossfadeSec}
          onChange={(value) => (value === 'automix' ? setAutomix(true) : setCrossfade(value))}
        />
        {automix && (
          <ChoiceRow
            icon={Sparkles}
            title="Blend Length"
            detail="The longest blend Automix makes, in bars."
            keywords={['automix', 'bars']}
            options={AUTOMIX_BARS.map((bars) => ({ value: bars, label: `${bars} bars` }))}
            value={automixBars}
            onChange={setAutomixBars}
          />
        )}
      </Group>
      <EqualizerSettings />
    </>
  );
}

function EqualizerSettings() {
  const { enabled, preset, gains, setEnabled, setPreset, setBandGain, reset } = useEqualizer();
  const presetEntries = Object.entries(EQ_PRESETS) as [Exclude<EqPresetId, 'custom'>, { label: string; gains: number[] }][];

  return (
    <Group header="Equalizer">
      <Toggle
        icon={SlidersHorizontal}
        label="Equalizer"
        detail="5-band Web Audio equalizer with presets."
        keywords={['eq', 'equalizer', 'bass', 'vocal', 'treble', 'audio']}
        checked={enabled}
        onChange={setEnabled}
      />
      <div className={settingsUi.row}>
        <div className="flex flex-1 flex-wrap items-center gap-2">
          {presetEntries.map(([id, item]) => (
            <button
              key={id}
              type="button"
              onClick={() => setPreset(id)}
              aria-pressed={preset === id}
              className={`rounded-pill px-3 py-1 type-callout transition-colors ${
                preset === id ? 'bg-key text-on-key' : 'bg-surface-variant text-primary hover:bg-quinary'
              }`}
            >
              {item.label}
            </button>
          ))}
          <button
            type="button"
            onClick={reset}
            className="ml-auto inline-flex items-center gap-1 rounded-pill px-2.5 py-1 type-callout text-secondary hover:bg-quinary hover:text-primary"
            title="Reset to Flat"
          >
            <RotateCcw size={14} />
            Reset
          </button>
        </div>
      </div>
      <div className={settingsUi.row}>
        <div className="grid w-full grid-cols-5 gap-3 py-1">
          {EQ_BANDS.map((band, i) => {
            const db = gains[i] ?? 0;
            return (
              <label key={band.frequency} className="flex flex-col items-center gap-1.5 text-center">
                <span className="type-caption text-secondary tabular-nums">{db > 0 ? `+${db}` : db} dB</span>
                <input
                  type="range"
                  min={-12}
                  max={12}
                  step={0.5}
                  value={db}
                  aria-label={`${band.label} gain`}
                  onChange={(e) => setBandGain(i, Number(e.currentTarget.value))}
                  className="h-24 w-2 cursor-pointer accent-key [writing-mode:vertical-lr] [direction:rtl]"
                />
                <span className="type-caption text-primary">{band.label}</span>
              </label>
            );
          })}
        </div>
      </div>
    </Group>
  );
}

/** Miscellaneous (SettingsSheet.kt MISCELLANEOUS): the player's smaller switches. */
export function MiscSettings() {
  const showBestPart = usePlayerOptions((s) => s.showBestPart);
  const showNerdStats = usePlayer((s) => s.showNerdStats);
  const { setShowBestPart } = usePlayerOptions.getState();
  return (
    <Group header="Miscellaneous">
      <QueueSettings />
      <Toggle
        icon={Music}
        label="Best Part Button"
        detail="A button on the artwork that skips to the part of the song people replay most."
        keywords={['best part', 'chorus', 'skip', 'replayed', 'highlight']}
        checked={showBestPart}
        onChange={setShowBestPart}
      />
      <Toggle
        icon={ChartColumn}
        label="Show Stats for Nerds"
        detail="Codec, bitrate and sample rate under the artist in the full-screen player, and what Automix is doing."
        keywords={['debug', 'bitrate', 'codec']}
        checked={showNerdStats}
        onChange={usePlayer.getState().setShowNerdStats}
      />
      {!isDesktopApp() && (
        <ButtonRow
          icon={Bug}
          title="Report a Bug"
          detail="Open a GitHub issue with your browser info."
          keywords={['bug', 'issue', 'report', 'github', 'support', 'feedback']}
          onClick={() => {
            const body = [
              '### What happened?',
              '<!-- Describe the bug and steps to reproduce -->',
              '',
              '### Environment',
              '- **App:** Platocord Web',
              `- **Browser:** ${navigator.userAgent}`,
            ].join('\n');
            const params = new URLSearchParams({ labels: 'bug', body });
            window.open(`https://github.com/aplatogg/Platocord/issues/new?${params.toString()}`, '_blank', 'noopener,noreferrer');
          }}
        />
      )}
    </Group>
  );
}
