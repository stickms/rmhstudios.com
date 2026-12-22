/**
 * The Options dialog's own words (c-tf2-game), for every `key` the model in
 * lib/tf2-game/client/menus/options.ts names. They are what a control says where the game's files do
 * not label it (no `.res`, or nothing published yet); the game's `#Token`s win where they exist.
 * Literal `t()` calls so the extractor and the default-drift gate see each one.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

export function useOptionStrings(): Readonly<Record<string, string>> {
  const { t } = useTranslation('c-tf2-game');
  return useMemo(
    () => ({
      // Tabs.
      tab_keyboard: t('set_keys', {
        defaultValue: 'Keyboard',
      }),
      tab_mouse: t('set_mouse', {
        defaultValue: 'Mouse',
      }),
      tab_audio: t('set_audio', {
        defaultValue: 'Audio',
      }),
      tab_video: t('set_video', {
        defaultValue: 'Video',
      }),
      tab_voice: t('opt_tab_voice', {
        defaultValue: 'Voice',
      }),
      tab_multiplayer: t('opt_tab_multiplayer', {
        defaultValue: 'Multiplayer',
      }),
      tab_controller: t('set_pad', {
        defaultValue: 'Controller',
      }),
      tab_touch: t('set_touch', {
        defaultValue: 'Touch',
      }),
      // Controls.
      set_dev_console: t('set_dev_console', {
        defaultValue: 'Developer console',
      }),
      dev_console_auto: t('dev_console_auto', {
        defaultValue: 'Automatic (on with a keyboard)',
      }),
      dev_console_on: t('dev_console_on', {
        defaultValue: 'On',
      }),
      dev_console_off: t('dev_console_off', {
        defaultValue: 'Off',
      }),
      opt_fastswitch: t('opt_fastswitch', {
        defaultValue: 'Fast weapon switch',
      }),
      set_invert: t('set_invert', {
        defaultValue: 'Invert mouse',
      }),
      opt_mouse_filter: t('opt_mouse_filter', {
        defaultValue: 'Mouse filter',
      }),
      set_sensitivity_aria: t('set_sensitivity_aria', {
        defaultValue: 'Mouse sensitivity',
      }),
      set_raw: t('set_raw', {
        defaultValue: 'Raw input (no acceleration)',
      }),
      opt_mouse_accel: t('opt_mouse_accel', {
        defaultValue: 'Mouse acceleration',
      }),
      opt_mouse_accel_amount: t('opt_mouse_accel_amount', {
        defaultValue: 'Acceleration amount',
      }),
      opt_m_yaw: t('opt_m_yaw', {
        defaultValue: 'Yaw (m_yaw)',
      }),
      opt_m_pitch: t('opt_m_pitch', {
        defaultValue: 'Pitch (m_pitch)',
      }),
      vol_master: t('vol_master', {
        defaultValue: 'Master volume',
      }),
      vol_music: t('vol_music', {
        defaultValue: 'Music',
      }),
      vol_sfx: t('vol_sfx', {
        defaultValue: 'Effects',
      }),
      opt_vol_voice_lines: t('opt_vol_voice_lines', {
        defaultValue: 'Voice lines',
      }),
      hud_captions: t('hud_captions', {
        defaultValue: 'Closed captions',
      }),
      opt_cc_off: t('opt_cc_off', {
        defaultValue: 'No captions',
      }),
      opt_cc_on: t('opt_cc_on', {
        defaultValue: 'Subtitles and sound captions',
      }),
      opt_resolution: t('opt_resolution', {
        defaultValue: 'Resolution scale',
      }),
      opt_res_auto: t('opt_res_auto', {
        defaultValue: 'Automatic',
      }),
      opt_res_100: t('opt_res_100', {
        defaultValue: '100%',
      }),
      opt_res_85: t('opt_res_85', {
        defaultValue: '85%',
      }),
      opt_res_70: t('opt_res_70', {
        defaultValue: '70%',
      }),
      opt_res_55: t('opt_res_55', {
        defaultValue: '55%',
      }),
      opt_res_40: t('opt_res_40', {
        defaultValue: '40%',
      }),
      set_quality: t('set_quality', {
        defaultValue: 'Quality',
      }),
      q_auto: t('q_auto', {
        defaultValue: 'Auto',
      }),
      q_low: t('q_low', {
        defaultValue: 'Low',
      }),
      q_medium: t('q_medium', {
        defaultValue: 'Medium',
      }),
      q_high: t('q_high', {
        defaultValue: 'High',
      }),
      set_fps: t('set_fps', {
        defaultValue: 'Show FPS',
      }),
      hud_flashing: t('hud_flashing', {
        defaultValue: 'Reduce flashing',
      }),
      opt_model_detail: t('opt_model_detail', {
        defaultValue: 'Model detail',
      }),
      opt_texture_detail: t('opt_texture_detail', {
        defaultValue: 'Texture detail',
      }),
      opt_effects_detail: t('opt_effects_detail', {
        defaultValue: 'Effect detail',
      }),
      opt_detail_auto: t('opt_detail_auto', {
        defaultValue: 'Automatic',
      }),
      opt_detail_high: t('opt_detail_high', {
        defaultValue: 'High',
      }),
      opt_detail_medium: t('opt_detail_medium', {
        defaultValue: 'Medium',
      }),
      opt_detail_low: t('opt_detail_low', {
        defaultValue: 'Low',
      }),
      opt_antialias: t('opt_antialias', {
        defaultValue: 'Antialiasing mode',
      }),
      opt_aa_off: t('opt_aa_off', {
        defaultValue: 'None',
      }),
      opt_aa_msaa: t('opt_aa_msaa', {
        defaultValue: 'Multisample',
      }),
      opt_filtering: t('opt_filtering', {
        defaultValue: 'Filtering mode',
      }),
      opt_aniso_1: t('opt_aniso_1', {
        defaultValue: 'Bilinear',
      }),
      opt_aniso_2: t('opt_aniso_2', {
        defaultValue: 'Anisotropic 2×',
      }),
      opt_aniso_4: t('opt_aniso_4', {
        defaultValue: 'Anisotropic 4×',
      }),
      opt_aniso_8: t('opt_aniso_8', {
        defaultValue: 'Anisotropic 8×',
      }),
      opt_aniso_16: t('opt_aniso_16', {
        defaultValue: 'Anisotropic 16×',
      }),
      set_fov_aria: t('set_fov_aria', {
        defaultValue: 'Field of view',
      }),
      set_vmfov_aria: t('set_vmfov_aria', {
        defaultValue: 'Viewmodel field of view',
      }),
      opt_voice_enable: t('opt_voice_enable', {
        defaultValue: 'Enable voice in this game',
      }),
      opt_spray: t('opt_spray', {
        defaultValue: 'Spray',
      }),
      opt_crosshair_on: t('opt_crosshair_on', {
        defaultValue: 'Draw the crosshair',
      }),
      hud_crosshair: t('hud_crosshair', {
        defaultValue: 'Crosshair',
      }),
      ch_default: t('ch_default', { defaultValue: 'Default' }),
      ch_crosshair1: t('ch_numbered', { defaultValue: 'Crosshair {{n}}', n: 1 }),
      ch_crosshair2: t('ch_numbered', { defaultValue: 'Crosshair {{n}}', n: 2 }),
      ch_crosshair3: t('ch_numbered', { defaultValue: 'Crosshair {{n}}', n: 3 }),
      ch_crosshair4: t('ch_numbered', { defaultValue: 'Crosshair {{n}}', n: 4 }),
      ch_crosshair5: t('ch_numbered', { defaultValue: 'Crosshair {{n}}', n: 5 }),
      ch_crosshair6: t('ch_numbered', { defaultValue: 'Crosshair {{n}}', n: 6 }),
      ch_crosshair7: t('ch_numbered', { defaultValue: 'Crosshair {{n}}', n: 7 }),
      ch_cross: t('ch_cross', {
        defaultValue: 'Cross',
      }),
      ch_cross_dot: t('ch_cross_dot', {
        defaultValue: 'Cross and dot',
      }),
      ch_dot: t('ch_dot', {
        defaultValue: 'Dot',
      }),
      ch_circle: t('ch_circle', {
        defaultValue: 'Circle',
      }),
      opt_ch_red: t('opt_ch_red', {
        defaultValue: 'Red',
      }),
      opt_ch_green: t('opt_ch_green', {
        defaultValue: 'Green',
      }),
      opt_ch_blue: t('opt_ch_blue', {
        defaultValue: 'Blue',
      }),
      opt_ch_scale: t('opt_ch_scale', {
        defaultValue: 'Scale',
      }),
      pad_look_aria: t('pad_look_aria', {
        defaultValue: 'Look speed',
      }),
      pad_deadzone_aria: t('pad_deadzone_aria', {
        defaultValue: 'Stick dead zone',
      }),
      pad_curve_aria: t('pad_curve_aria', {
        defaultValue: 'Response curve',
      }),
      pad_invert: t('pad_invert', {
        defaultValue: 'Invert look',
      }),
      touch_mode: t('touch_mode', {
        defaultValue: 'On-screen controls',
      }),
      touch_auto: t('touch_auto', {
        defaultValue: 'Automatic',
      }),
      touch_on: t('touch_on', {
        defaultValue: 'Always',
      }),
      touch_off: t('touch_off', {
        defaultValue: 'Never',
      }),
      touch_look_aria: t('touch_look_aria', {
        defaultValue: 'Touch look sensitivity',
      }),
      touch_size_aria: t('touch_size_aria', {
        defaultValue: 'Touch button size',
      }),
      touch_haptics: t('touch_haptics', {
        defaultValue: 'Vibration',
      }),
      hud_autoreload: t('hud_autoreload', {
        defaultValue: 'Automatic reload',
      }),
      hud_hitsound: t('hud_hitsound', {
        defaultValue: 'Hit sound',
      }),
      hud_damage: t('hud_damage', {
        defaultValue: 'Damage numbers',
      }),
      opt_cat_combat: t('opt_cat_combat', {
        defaultValue: 'Combat',
      }),
      opt_cat_hud: t('opt_cat_hud', {
        defaultValue: 'HUD',
      }),
    }),
    [t],
  );
}
