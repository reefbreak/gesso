//! What each stage of the Music Video page shows: its work in the middle column, and its
//! settings, run button and cost in the options panel.

use std::path::{Path, PathBuf};

use egui::{Align2, Color32, FontId, Rect, Sense, Ui, pos2, vec2};

use super::workshop::Target;
use super::{Action, Frames, MusicVideoPage, ONE_SHOT_STEPS, RESOLUTIONS, TIERS, kind_title};
use crate::backend::local::library::file_url;
use crate::backend::local::song::cut::{self, Aspect, Format, Grade};
use crate::backend::local::song::plan::{self, Energy, Pace, SongLength};
use crate::backend::local::song::project::{Quality, ReferenceKind, Stage, Summary};
use crate::backend::local::song::writer::{Chapter, Subject, Swatch};
use crate::backend::local::song::{SongEstimate, Writer, thumb_path};
use crate::backend::media_cache::{Lookup, MediaCache};
use crate::backend::video::VideoPlayer;
use crate::overlays::lightbox::fit_inside;
use crate::pages::common::{AppRequest, Env, pick_files};
use crate::pages::tools::{field, panel, prompt_field, segmented};
use crate::prompt_box::refs::RefKind;
use crate::shell::usd;
use crate::theme;
use crate::ui::icons::{self, Icon};
use crate::ui::waveform::{self, format_time};
use crate::ui::widgets;

const CARD_GAP: f32 = 12.0;
/// Scene and reference cards are at least this wide; the grid fits as many columns as it can.
const CARD_MIN_WIDTH: f32 = 210.0;
/// The fade lengths offered on the Final Video stage, in seconds, and their labels.
const FADE_SECONDS: [f64; 5] = [0.0, 0.5, 1.0, 2.0, 3.0];
const FADE_LABELS: [&str; 5] = ["Off", "\u{bd} s", "1 s", "2 s", "3 s"];
const CARD_TEXT_HEIGHT: f32 = 54.0;
/// The line under a scene's card for what is sung over it: read across the grid, the song's words
/// run under the pictures like a track.
const CARD_LYRIC_HEIGHT: f32 = 18.0;
const TIMELINE_HEIGHT: f32 = 28.0;
/// Reference cards are bigger: there are only a handful, and they're looked at closely.
const REFERENCE_MIN_WIDTH: f32 = 240.0;
/// What the writer's calls cost, near enough: a few thousand tokens each.
const CENTS: &str = "< 1\u{a2}";
const A_CENT: &str = "\u{2248} 1\u{a2}";
/// Lyrics and briefs read best in a column, not the full width of a wide window.
const TEXT_COLUMN: f32 = 760.0;

/// The height of the band across the stage that says what a one shot is doing.
const ONE_SHOT_BAND: f32 = 48.0;

pub(super) fn show(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  ui.painter().rect(stage, theme::RADIUS, theme::fade(theme::INK, 0.012), theme::hairline(), egui::StrokeKind::Inside);
  // A one shot works without anyone pressing the buttons, so it says so across the top of the
  // stage: a spinner, what it is doing and how far it has got.
  let whole = Rect::from_min_max(stage.min, panel_rect.max);
  let (stage, panel_rect, working) = match &page.auto {
    Some(auto) => {
      let band = Rect::from_min_size(whole.min, vec2(whole.width(), ONE_SHOT_BAND));
      let snag = auto.snag.clone();
      let colour = if snag.is_some() { theme::BAD } else { theme::ACCENT };
      ui.painter().rect_filled(band, theme::RADIUS, theme::fade(colour, 0.14));
      // The macro bar: the steps of a one shot, those done filled in.
      let at = ONE_SHOT_STEPS.iter().position(|step| *step == auto.step).unwrap_or(0);
      let bar = Rect::from_min_max(pos2(band.left() + 16.0, band.top() + 10.0), pos2(band.right() - 16.0, band.top() + 16.0));
      let gap = 3.0;
      let width = (bar.width() - gap * (ONE_SHOT_STEPS.len() as f32 - 1.0)) / ONE_SHOT_STEPS.len() as f32;
      for (n, step) in ONE_SHOT_STEPS.iter().enumerate() {
        let piece = Rect::from_min_size(pos2(bar.left() + n as f32 * (width + gap), bar.top()), vec2(width, bar.height()));
        let fill = if n < at { colour } else if n == at { theme::fade(colour, 0.55) } else { theme::fade(theme::INK, 0.12) };
        ui.painter().rect_filled(piece, 2.0, fill);
        ui.interact(piece, ui.id().with(("one-shot-step", n)), Sense::hover()).on_hover_text(*step);
      }
      let busy = page.busy();
      let text_y = band.bottom() - 16.0;
      if busy && snag.is_none() {
        icons::paint_spinner(ui, Rect::from_center_size(pos2(band.left() + 24.0, text_y), vec2(16.0, 16.0)), colour);
        ui.ctx().request_repaint();
      }
      let line = match &snag {
        Some(why) => format!("Needs your input \u{b7} {}", why.lines().next().unwrap_or_default()),
        None => {
          let beside = auto.side.map(|side| format!(" \u{b7} beside it: {}", page.sync_line().unwrap_or_else(|| side.to_owned()))).unwrap_or_default();
          format!("One shot \u{b7} step {} of {} \u{b7} {}{beside}", at + 1, ONE_SHOT_STEPS.len(), page.progress_line().or_else(|| page.sync_line()).unwrap_or_else(|| format!("{}\u{2026}", auto.step)))
        },
      };
      let font = FontId::new(13.0, theme::medium());
      ui.painter().text(pos2(band.left() + 42.0, text_y), Align2::LEFT_CENTER, fit_text(ui, &line, &font, band.width() - 60.0), font, theme::INK);
      // Under the band, where the idea came from: what was asked for and what was found.
      let mut below = pos2(whole.left(), band.bottom() + 8.0);
      if let Some(inspiration) = page.project.inspiration.clone() {
        let text_font = FontId::new(12.5, egui::FontFamily::Proportional);
        let asked = if inspiration.asked.trim().is_empty() { "anything current".to_owned() } else { inspiration.asked.trim().to_owned() };
        let body = format!("Found: {}{}", inspiration.found.trim(), if inspiration.why_now.trim().is_empty() { String::new() } else { format!("\n{}", inspiration.why_now.trim()) });
        let galley = ui.painter().layout(body, text_font, theme::INK, whole.width() - 32.0 - 150.0);
        let height = galley.size().y.max(18.0) + 20.0;
        let card = Rect::from_min_size(pos2(whole.left(), below.y), vec2(whole.width(), height));
        ui.painter().rect(card, theme::RADIUS, theme::WASH, theme::hairline(), egui::StrokeKind::Inside);
        ui.painter().text(pos2(card.left() + 16.0, card.top() + 10.0), Align2::LEFT_TOP, "INSPIRATION", FontId::new(10.0, theme::mono()), theme::FAINT);
        ui.painter().text(pos2(card.left() + 16.0, card.top() + 26.0), Align2::LEFT_TOP, format!("Asked for: {asked}"), FontId::new(12.0, theme::mono()), theme::MUTED);
        ui.painter().galley(pos2(card.left() + 16.0 + 150.0, card.top() + 10.0), galley, theme::INK);
        below.y = card.bottom() + 8.0;
      }
      (Rect::from_min_max(below, stage.max), Rect::from_min_max(pos2(panel_rect.left(), below.y), panel_rect.max), snag.is_none())
    },
    None => (stage, panel_rect, false),
  };
  // While the one shot works the stages are only to watch: nothing in them takes a click, and
  // they are dimmed to say so. When it needs input they come back.
  ui.add_enabled_ui(!working, |ui| {
    show_stage(page, ui, env, stage, panel_rect, actions);
  });
  if working {
    ui.painter().rect_filled(Rect::from_min_max(stage.min, panel_rect.max), theme::RADIUS, theme::fade(theme::BG, 0.45));
  }
}

fn show_stage(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  match page.stage {
    Stage::Idea => idea(page, ui, env, stage, panel_rect, actions),
    Stage::Lyrics => lyrics(page, ui, stage, panel_rect, actions),
    Stage::Song => song(page, ui, env, stage, panel_rect, actions),
    Stage::Analysis => analysis(page, ui, env, stage, panel_rect, actions),
    Stage::Style => style(page, ui, stage, panel_rect, actions),
    Stage::Brief => brief(page, ui, stage, panel_rect, actions),
    Stage::References => references(page, ui, env, stage, panel_rect, actions),
    Stage::Scenes => scenes(page, ui, env, stage, panel_rect, actions),
    Stage::Shots => shots(page, ui, env, stage, panel_rect, actions),
    Stage::Final => final_video(page, ui, env, stage, panel_rect, actions),
  }
}

// --- Home ------------------------------------------------------------------------------------

/// The front of the page: every saved video with its stage, date and cost, to open, and a new
/// one to start.
pub(super) fn home(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, actions: &mut Vec<Action>) {
  ui.painter().rect(stage, theme::RADIUS, theme::fade(theme::INK, 0.012), theme::hairline(), egui::StrokeKind::Inside);
  let busy = page.busy();
  let videos: Vec<Summary> = page.recent.iter().flatten().cloned().collect();
  column(ui, stage, "home", |ui| {
    widgets::hud(ui, "Music video", theme::FAINT);
    ui.add_space(6.0);
    ui.label(widgets::heading("Your videos", 30.0));
    ui.add_space(4.0);
    ui.label(egui::RichText::new("From an idea to a finished film: lyrics, a song, a storyboard, clips and the cut, each saved as you go. Open one to carry on, or start a new one.").size(13.5).color(theme::MUTED));
    ui.add_space(16.0);
    ui.horizontal(|ui| {
      if widgets::button(ui, Some(Icon::Plus), "New video", widgets::Kind::Accent, 160.0, 34.0).clicked() {
        actions.push(Action::New);
      }
      ui.add_space(8.0);
      if widgets::button(ui, Some(Icon::Sparkles), "One shot", widgets::Kind::Secondary, 150.0, 34.0).clicked() {
        actions.push(Action::OneShot);
      }
    });
    ui.add_space(18.0);
    let archived: Vec<Summary> = videos.iter().filter(|v| v.archived).cloned().collect();
    let videos: Vec<Summary> = videos.into_iter().filter(|v| !v.archived).collect();
    if videos.is_empty() {
      empty(ui, Icon::Film, "No videos yet", "Start one with New video. It is saved as you go and listed here.");
    }
    for summary in &videos {
      // The video a run is going on can be opened to watch it; others wait for it to finish,
      // since the run writes into the open video.
      let running = summary.id == page.project.id && busy;
      let openable = running || !busy;
      let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), if openable { Sense::click() } else { Sense::hover() });
      ui.painter().rect(row, theme::RADIUS, if resp.hovered() && openable { theme::WASH_HOVER } else { theme::WASH }, if running { egui::Stroke::new(1.0, theme::ACCENT) } else { theme::hairline() }, egui::StrokeKind::Inside);
      let width = row.width() - 28.0;
      let (title_font, meta_font) = (FontId::new(15.0, theme::medium()), FontId::new(11.5, theme::mono()));
      ui.painter().text(pos2(row.left() + 14.0, row.top() + 19.0), Align2::LEFT_CENTER, fit_text(ui, &summary.title, &title_font, width - 90.0), title_font, theme::INK);
      let scenes = if summary.shots == 0 { String::new() } else { format!(" \u{b7} {} scene{}", summary.shots, plural(summary.shots)) };
      let state = match (running, page.auto.as_ref()) {
        (true, Some(auto)) if auto.snag.is_some() => format!("One shot \u{b7} needs your input at {}", auto.step),
        (true, Some(auto)) => format!("One shot running \u{b7} {}", page.progress_line().unwrap_or_else(|| auto.step.to_owned())),
        (true, None) => page.progress_line().or_else(|| page.sync_line()).unwrap_or_else(|| "Working".to_owned()),
        (false, _) => format!("{} \u{b7} {}{scenes}", summary.stage.label(), day(&summary.updated_at)),
      };
      if running {
        icons::paint_spinner(ui, Rect::from_center_size(pos2(row.left() + 20.0, row.bottom() - 15.0), vec2(12.0, 12.0)), theme::ACCENT);
        ui.ctx().request_repaint();
      }
      ui.painter().text(pos2(row.left() + if running { 32.0 } else { 14.0 }, row.bottom() - 15.0), Align2::LEFT_CENTER, fit_text(ui, &state, &meta_font, width - 110.0), meta_font, if running { theme::ACCENT } else { theme::MUTED });
      ui.painter().text(pos2(row.right() - 50.0, row.center().y), Align2::RIGHT_CENTER, usd(page.cost_of_saved(env.backend, summary)), FontId::new(13.0, theme::mono()), theme::MUTED);
      // Put away, out of the list; nothing is deleted.
      let put_away = Rect::from_center_size(pos2(row.right() - 24.0, row.center().y), vec2(28.0, 28.0));
      let archive = ui.put(put_away, |ui: &mut Ui| widgets::ghost(ui, Icon::Box, None, "Archive: put this video away under Archived. Nothing is deleted.", false));
      if archive.clicked() && !running {
        actions.push(Action::Archive(summary.id.clone(), true));
      }
      let resp = if openable { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_text("A run is going on another video; it can be opened once that finishes.") };
      if resp.clicked() && openable && !archive.hovered() {
        actions.push(if running { Action::Watch } else { Action::Open(summary.id.clone()) });
      }
      ui.add_space(6.0);
    }
    if !archived.is_empty() {
      ui.add_space(10.0);
      ui.horizontal(|ui| {
        widgets::hud(ui, &format!("Archived \u{b7} {}", archived.len()), theme::FAINT);
        if widgets::ghost(ui, if page.show_archived { Icon::ChevronUp } else { Icon::ChevronDown }, Some(if page.show_archived { "Hide" } else { "Show" }), "Videos put away. They are kept whole and can be brought back.", false).clicked() {
          page.show_archived = !page.show_archived;
        }
      });
      if page.show_archived {
        ui.add_space(6.0);
        for summary in &archived {
          let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), if busy { Sense::hover() } else { Sense::click() });
          ui.painter().rect(row, theme::RADIUS, if resp.hovered() && !busy { theme::WASH_HOVER } else { theme::WASH }, theme::hairline(), egui::StrokeKind::Inside);
          let font = FontId::new(14.0, theme::medium());
          ui.painter().text(pos2(row.left() + 14.0, row.center().y), Align2::LEFT_CENTER, fit_text(ui, &summary.title, &font, row.width() - 200.0), font, theme::MUTED);
          ui.painter().text(pos2(row.right() - 110.0, row.center().y), Align2::RIGHT_CENTER, format!("{} \u{b7} {}", summary.stage.label(), day(&summary.updated_at)), FontId::new(11.5, theme::mono()), theme::FAINT);
          let bring_back = Rect::from_center_size(pos2(row.right() - 50.0, row.center().y), vec2(90.0, 26.0));
          if ui.put(bring_back, |ui: &mut Ui| widgets::button(ui, Some(Icon::RotateCw), "Restore", widgets::Kind::Secondary, 90.0, 26.0)).clicked() {
            actions.push(Action::Archive(summary.id.clone(), false));
          }
          if resp.clicked() && !busy {
            actions.push(Action::Open(summary.id.clone()));
          }
          ui.add_space(6.0);
        }
      }
    }
    ui.add_space(18.0);
    widgets::hud(ui, "One shot settings", theme::FAINT);
    ui.add_space(6.0);
    card(ui, "One shot".to_owned(), |ui| {
      ui.label(small("Searches the web for something trending this week, writes a song about it, makes the song, the look, the storyboard, the stills, the clips, the lip sync and the cut, pressing every button for you at draft quality. It stops at the first thing that fails and leaves the video where it got to; the rail shows where it is and lets you stop it. Reckon on a few dollars and twenty minutes or so for a two-minute song."));
      ui.add_space(6.0);
      ui.label(label("What it should be about (optional)"));
      prompt_field(ui, "mv-auto-about", &mut page.auto_about, "Anything, or an area: tech, sport, a meme, the gorge\u{2026}");
      // What a one shot decides up front, since no one is there to decide it stage by stage.
      let settings = &mut page.auto_settings;
      ui.add_space(8.0);
      ui.checkbox(&mut settings.lip_sync, "The performer sings on camera (lip sync, needs fal)");
      ui.add_space(6.0);
      ui.label(label("Song length"));
      length_choice(ui, &mut settings.song_length);
      ui.add_space(6.0);
      ui.label(label("Pace"));
      if let Some(i) = segmented(ui, &Pace::ALL.map(Pace::label), Pace::ALL.iter().position(|p| *p == settings.pace).unwrap_or(1)) {
        settings.pace = Pace::ALL[i];
      }
      ui.add_space(6.0);
      ui.label(label("Picture"));
      if let Some(i) = segmented(ui, &["16:9 wide", "9:16 tall"], usize::from(settings.aspect == Aspect::Tall)) {
        settings.aspect = if i == 1 { Aspect::Tall } else { Aspect::Wide };
      }
      ui.add_space(6.0);
      ui.label(label("Cut to"));
      if let Some(i) = segmented(ui, &Format::ALL.map(Format::label), Format::ALL.iter().position(|f| *f == settings.format).unwrap_or(0)) {
        settings.format = Format::ALL[i];
      }
      ui.add_space(6.0);
      ui.label(label("Quality"));
      if let Some(i) = segmented(ui, &Quality::ALL.map(Quality::label), Quality::ALL.iter().position(|q| *q == settings.quality).unwrap_or(0)) {
        settings.quality = Quality::ALL[i];
      }
      ui.label(small("Final draws every still with the best models and films every clip on Veo 3.1 at once, with no draft to check first: several times the cost."));
    });
  });
}

// --- Idea ------------------------------------------------------------------------------------

fn idea(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  let mut changed = false;
  column(ui, stage, "idea", |ui| {
    heading(ui, Stage::Idea, "What's the song?", "Describe the song you want: what it's about, how it should feel, the kind of music. The writer turns it into lyrics and a music direction you can edit.");
    changed |= text_box(ui, "mv-idea", &mut page.project.idea, "A snarling big-beat anthem about the people who write prompts and wrangle agents all day\u{2026}", 6);
    if let Some(inspiration) = page.project.inspiration.clone() {
      ui.add_space(12.0);
      card(ui, "Inspiration".to_owned(), |ui| {
        ui.label(small(&format!("Asked for: {}", if inspiration.asked.trim().is_empty() { "anything current" } else { inspiration.asked.trim() })));
        ui.label(body(&format!("Found: {}", inspiration.found.trim())));
        if !inspiration.why_now.trim().is_empty() {
          ui.label(body(&inspiration.why_now));
        }
        ui.label(small("Found by searching the web when the one shot started. The idea above was written from it; edit it as you like."));
      });
    }
    ui.add_space(18.0);
    let others: Vec<_> = page.recent.iter().flatten().filter(|s| s.id != page.project.id).cloned().collect();
    widgets::hud(ui, "Your videos", theme::FAINT);
    ui.add_space(6.0);
    if others.is_empty() {
      ui.label(egui::RichText::new("Videos you start are saved as you go, and your other ones are listed here to come back to.").size(13.0).color(theme::FAINT));
    }
    for summary in &others {
      let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), if busy { Sense::hover() } else { Sense::click() });
      ui.painter().rect(row, theme::RADIUS, if resp.hovered() && !busy { theme::WASH_HOVER } else { theme::WASH }, theme::hairline(), egui::StrokeKind::Inside);
      ui.painter().text(pos2(row.left() + 14.0, row.center().y), Align2::LEFT_CENTER, &summary.title, FontId::new(14.0, theme::medium()), theme::INK);
      let detail = format!("{} \u{b7} {} \u{b7} {}", usd(page.cost_of_saved(env.backend, summary)), summary.stage.label(), day(&summary.updated_at));
      ui.painter().text(pos2(row.right() - 14.0, row.center().y), Align2::RIGHT_CENTER, detail, FontId::new(11.5, theme::mono()), theme::MUTED);
      if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !busy {
        actions.push(Action::Open(summary.id.clone()));
      }
      ui.add_space(6.0);
    }
  });
  let has_idea = !page.project.idea.trim().is_empty();
  let has_lyrics = !page.project.lyrics.trim().is_empty();
  let line = page.progress_line().filter(|_| page.running_here());
  panel(ui, panel_rect, "Idea", "Start from an idea, or bring your own lyrics.", |ui| {
    changed |= length_choice(ui, &mut page.project.song_length);
    ui.label(small("How long a song to write for. The writer fits the number of verses and choruses to it."));
    writer_choice(ui, &mut page.writer);
    error_line(ui, page.error.as_deref());
    if run_button(ui, Icon::Sparkles, if has_lyrics { "Write it again" } else { "Write the song" }, Some(CENTS.to_owned()), has_idea && !busy, line.as_deref()) {
      actions.push(Action::Write { rewrite: false });
    }
    ui.add_space(10.0);
    if secondary(ui, Icon::Pencil, if has_lyrics { "Go to the lyrics" } else { "Write my own lyrics" }, !busy) {
      actions.push(Action::OwnLyrics);
    }
  });
  if changed {
    page.touch(ui);
  }
}

// --- Lyrics ----------------------------------------------------------------------------------

fn lyrics(page: &mut MusicVideoPage, ui: &mut Ui, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  let mut changed = false;
  column(ui, stage, "lyrics", |ui| {
    heading(ui, Stage::Lyrics, "Lyrics", "Edit anything. Section tags in square brackets, like [Verse 1] and [Chorus], tell the music model the song's shape; a tag with no lines under it is instrumental.");
    ui.label(label("Title"));
    changed |= ui.add(egui::TextEdit::singleline(&mut page.project.title).desired_width(f32::INFINITY).font(FontId::new(20.0, theme::display())).margin(egui::Margin::symmetric(10, 8))).changed();
    ui.add_space(12.0);
    ui.label(label("Lyrics"));
    let rows = page.project.lyrics.lines().count().max(16) + 2;
    changed |= text_box(ui, "mv-lyrics", &mut page.project.lyrics, "[Verse 1]\n\u{2026}", rows);
    ui.add_space(18.0);
    earlier_lyrics(page, ui, busy, actions);
  });
  let has_lyrics = !page.project.lyrics.trim().is_empty();
  let line = page.progress_line().filter(|_| page.running_here());
  panel(ui, panel_rect, "Lyrics", "The words and the music direction the song is made from.", |ui| {
    field(ui, "Music direction");
    let before = page.project.style.clone();
    prompt_field(ui, "mv-style", &mut page.project.style, "Genre and era, tempo, instruments, how the vocal is delivered. No artist or song names: the music model refuses them.");
    changed |= before != page.project.style;
    field(ui, "Change something");
    prompt_field(ui, "mv-notes", &mut page.notes, "Make the chorus shorter and angrier\u{2026}");
    writer_choice(ui, &mut page.writer);
    error_line(ui, page.error.as_deref());
    if run_button(ui, Icon::RotateCw, "Rewrite", Some(CENTS.to_owned()), has_lyrics && !page.notes.trim().is_empty() && !busy, line.as_deref()) {
      actions.push(Action::Write { rewrite: true });
    }
    next_button(ui, Stage::Song, has_lyrics, actions);
  });
  if changed {
    page.touch(ui);
  }
}

/// The earlier versions of the words, newest first: click one to read it, then restore it or
/// leave it. Restoring keeps the present words as a version too.
fn earlier_lyrics(page: &mut MusicVideoPage, ui: &mut Ui, busy: bool, actions: &mut Vec<Action>) {
  let kept = page.project.lyric_versions.iter().any(|v| v.title == page.project.title && v.style == page.project.style && v.lyrics == page.project.lyrics);
  ui.horizontal(|ui| {
    widgets::hud(ui, "Earlier versions", theme::FAINT);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
      if secondary(ui, Icon::Plus, if kept { "This version is kept" } else { "Keep this version" }, !kept && !page.project.lyrics.trim().is_empty()) {
        actions.push(Action::KeepLyrics);
      }
    });
  });
  ui.add_space(6.0);
  if page.project.lyric_versions.is_empty() {
    ui.label(egui::RichText::new("A rewrite, a new song or going back to an older version keeps the words as they were, and they're listed here.").size(13.0).color(theme::FAINT));
    return;
  }
  for (index, version) in page.project.lyric_versions.iter().enumerate().rev() {
    let open = page.viewing_lyrics == Some(index);
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    ui.painter().rect(row, theme::RADIUS, if open { theme::WASH_SELECTED } else if resp.hovered() { theme::WASH_HOVER } else { theme::WASH }, theme::hairline(), egui::StrokeKind::Inside);
    let first_line = version.lyrics.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('[')).unwrap_or_default();
    let name = format!("{} \u{b7} {}", if version.title.trim().is_empty() { "Untitled" } else { version.title.trim() }, first_line);
    let width = row.width() - 28.0;
    let (title_font, meta_font) = (FontId::new(13.5, theme::medium()), FontId::new(11.5, theme::mono()));
    ui.painter().text(pos2(row.left() + 14.0, row.top() + 16.0), Align2::LEFT_CENTER, fit_text(ui, &name, &title_font, width), title_font, theme::INK);
    ui.painter().text(pos2(row.left() + 14.0, row.bottom() - 14.0), Align2::LEFT_CENTER, fit_text(ui, &format!("{} \u{b7} {}", when(&version.at), version.why), &meta_font, width), meta_font, theme::MUTED);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
      page.viewing_lyrics = if open { None } else { Some(index) };
    }
    ui.add_space(6.0);
    if open {
      card(ui, "Music direction".to_owned(), |ui| {
        ui.label(body(&version.style));
      });
      card(ui, "Lyrics".to_owned(), |ui| {
        ui.label(body(&version.lyrics));
        ui.add_space(10.0);
        if secondary(ui, Icon::RotateCw, "Go back to this version", !busy) {
          actions.push(Action::RestoreLyrics(index));
        }
        ui.label(small("The words in the box now are kept as a version first."));
      });
    }
  }
}

/// A scene's earlier versions, newest first: each is its words and pictures as they stood
/// before a change. Click one to read it, then go back to it or leave it.
fn scene_versions(page: &mut MusicVideoPage, ui: &mut Ui, cache: &mut MediaCache, index: usize, busy: bool, actions: &mut Vec<Action>) {
  let shot = &page.project.shots[index];
  widgets::hud(ui, "Earlier versions of this scene", theme::FAINT);
  ui.add_space(4.0);
  if secondary(ui, Icon::Plus, "Keep this version", !shot.image.trim().is_empty()) {
    actions.push(Action::KeepScene(index));
  }
  ui.add_space(8.0);
  if shot.versions.is_empty() {
    ui.label(small("Every redraw, new clip, lip sync or rewrite keeps the scene as it was, words and pictures together, and it's listed here to go back to."));
    return;
  }
  for (n, version) in shot.versions.iter().enumerate().rev() {
    let open = page.viewing_scene_version == Some(n);
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    ui.painter().rect(row, theme::RADIUS, if open { theme::WASH_SELECTED } else if resp.hovered() { theme::WASH_HOVER } else { theme::WASH }, theme::hairline(), egui::StrokeKind::Inside);
    let picture = Rect::from_min_size(pos2(row.left() + 8.0, row.top() + 8.0), vec2(85.0, 48.0));
    thumbnail(ui, picture, cache, version.draft.still.as_deref().or(version.finished.still.as_deref()), Icon::Image);
    let text_left = picture.right() + 12.0;
    let width = row.right() - 10.0 - text_left;
    let (title_font, meta_font) = (FontId::new(13.0, theme::medium()), FontId::new(11.0, theme::mono()));
    ui.painter().text(pos2(text_left, row.top() + 18.0), Align2::LEFT_CENTER, fit_text(ui, &version.image, &title_font, width), title_font, theme::INK);
    let has = [version.draft.still.is_some().then_some("still"), version.draft.end_still.is_some().then_some("ending"), version.draft.clip.is_some().then_some("clip"), version.draft.synced.is_some().then_some("lip sync"), version.finished.still.is_some().then_some("final")].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let meta = format!("{} \u{b7} {}{}", when(&version.at), version.why, if has.is_empty() { String::new() } else { format!(" \u{b7} {has}") });
    ui.painter().text(pos2(text_left, row.bottom() - 16.0), Align2::LEFT_CENTER, fit_text(ui, &meta, &meta_font, width), meta_font, theme::MUTED);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
      page.viewing_scene_version = if open { None } else { Some(n) };
    }
    ui.add_space(6.0);
    if open {
      card(ui, "As it was".to_owned(), |ui| {
        ui.label(small("Opening frame"));
        ui.label(body(&version.image));
        if !version.motion.trim().is_empty() {
          ui.label(small("What moves"));
          ui.label(body(&version.motion));
        }
        if !version.ending.trim().is_empty() {
          ui.label(small("Ending frame"));
          ui.label(body(&version.ending));
        }
        ui.add_space(8.0);
        if secondary(ui, Icon::RotateCw, "Go back to this version", !busy) {
          actions.push(Action::RestoreScene(index, n));
        }
        ui.label(small("Brings back its words and pictures. The scene as it is now is kept as a version first."));
      });
    }
  }
}

/// Earlier plans of the scenes, newest first: open one to see what it held, and go back to it.
fn earlier_plans(page: &mut MusicVideoPage, ui: &mut Ui, busy: bool, actions: &mut Vec<Action>) {
  widgets::hud(ui, "Earlier plans", theme::FAINT);
  ui.add_space(6.0);
  for (index, plan) in page.project.plan_versions.iter().enumerate().rev() {
    let open = page.viewing_plan == Some(index);
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    ui.painter().rect(row, theme::RADIUS, if open { theme::WASH_SELECTED } else if resp.hovered() { theme::WASH_HOVER } else { theme::WASH }, theme::hairline(), egui::StrokeKind::Inside);
    let stills = plan.shots.iter().filter(|shot| shot.draft.still.is_some()).count();
    let clips = plan.shots.iter().filter(|shot| shot.draft.clip.is_some()).count();
    let width = row.width() - 28.0;
    let meta_font = FontId::new(11.5, theme::mono());
    ui.painter().text(pos2(row.left() + 14.0, row.top() + 16.0), Align2::LEFT_CENTER, format!("{} scenes", plan.shots.len()), FontId::new(13.5, theme::medium()), theme::INK);
    ui.painter().text(pos2(row.left() + 14.0, row.bottom() - 14.0), Align2::LEFT_CENTER, fit_text(ui, &format!("{} \u{b7} {stills} still{}, {clips} clip{}{}", when(&plan.at), plural(stills), plural(clips), if plan.cut.is_some() { ", and the film" } else { "" }), &meta_font, width), meta_font, theme::MUTED);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
      page.viewing_plan = if open { None } else { Some(index) };
    }
    ui.add_space(6.0);
    if open {
      card(ui, "Its scenes".to_owned(), |ui| {
        for (n, shot) in plan.shots.iter().enumerate().take(6) {
          ui.label(small(&format!("{}. {}", n + 1, shot.image.chars().take(90).collect::<String>())));
        }
        if plan.shots.len() > 6 {
          ui.label(small(&format!("\u{2026} and {} more", plan.shots.len() - 6)));
        }
        ui.add_space(8.0);
        if secondary(ui, Icon::RotateCw, "Go back to this plan", !busy) {
          actions.push(Action::UsePlan(index));
        }
        ui.label(small("The plan in use now is kept here the same way."));
      });
    }
  }
}

// --- Song ------------------------------------------------------------------------------------

/// The song's earlier takes, newest first: click one to listen, then go back to it or leave it.
/// Each keeps the analysis, scenes, clips and cut that were made for it.
fn earlier_takes(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, busy: bool, actions: &mut Vec<Action>) {
  widgets::hud(ui, "Earlier takes", theme::FAINT);
  ui.add_space(6.0);
  for (index, take) in page.project.song_takes.iter().enumerate().rev() {
    let open = page.viewing_take == Some(index);
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    ui.painter().rect(row, theme::RADIUS, if open { theme::WASH_SELECTED } else if resp.hovered() { theme::WASH_HOVER } else { theme::WASH }, theme::hairline(), egui::StrokeKind::Inside);
    let name = take.track.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let scenes = take.timed.shots.len();
    let kept = match (scenes, take.timed.cut.is_some()) {
      (0, _) => "no scenes kept".to_owned(),
      (n, false) => format!("{n} scene{} kept", plural(n)),
      (n, true) => format!("{n} scene{} and the film kept", plural(n)),
    };
    let width = row.width() - 28.0;
    let (title_font, meta_font) = (FontId::new(13.5, theme::medium()), FontId::new(11.5, theme::mono()));
    let title = if take.track.model.is_empty() { name.clone() } else { format!("{name} \u{b7} {}", take.track.model) };
    ui.painter().text(pos2(row.left() + 14.0, row.top() + 16.0), Align2::LEFT_CENTER, fit_text(ui, &title, &title_font, width), title_font, theme::INK);
    ui.painter().text(pos2(row.left() + 14.0, row.bottom() - 14.0), Align2::LEFT_CENTER, fit_text(ui, &format!("{} \u{b7} {kept}", when(&take.at)), &meta_font, width), meta_font, theme::MUTED);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
      page.viewing_take = if open { None } else { Some(index) };
    }
    ui.add_space(6.0);
    if open {
      card(ui, "Listen".to_owned(), |ui| {
        if let Some(made_from) = &take.track.made_from {
          let first: Vec<&str> = made_from.lyrics.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('[')).take(2).collect();
          ui.label(small(&format!("Made from: \"{}\u{2026}\"{}", first.join(" / "), if made_from.lyrics.trim() == page.project.lyrics.trim() { " (the words in the Lyrics box now)" } else { " (the Lyrics box has changed since)" })));
          ui.add_space(6.0);
        }
        waveform::player(ui, ui.id().with(("mv-take", index)), env.audio, &file_url(&take.track.path), None, false);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
          if secondary(ui, Icon::RotateCw, "Go back to this take", !busy) {
            actions.push(Action::UseTake(index));
          }
          if secondary(ui, Icon::Folder, "Show the file", true) {
            actions.push(Action::Reveal(take.track.path.clone()));
          }
        });
        ui.label(small("The take in use now is set aside with its scenes, the same way, so you can switch back and forth."));
      });
    }
  }
}


fn song(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  let mut changed = false;
  column(ui, stage, "song", |ui| {
    heading(ui, Stage::Song, "Song", "Lyria sings the lyrics to your music direction. Or bring a track you made elsewhere: the video stages work the same either way.");
    match &page.project.track {
      Some(track) => {
        card(ui, if track.model.is_empty() { "Your track".to_owned() } else { format!("Made by {}", track.model) }, |ui| {
          waveform::player(ui, ui.id().with("mv-song"), env.audio, &file_url(&track.path), None, false);
        });
        if !track.sung.trim().is_empty() {
          card(ui, "What the model says it sang".to_owned(), |ui| {
            ui.label(body(&track.sung));
          });
        }
      },
      None => empty(ui, Icon::Music, "No song yet", "Generate one, or import a track."),
    }
    if !page.project.song_takes.is_empty() {
      ui.add_space(18.0);
      earlier_takes(page, ui, env, busy, actions);
    }
  });
  let cost = env.backend.estimate_song(&SongEstimate::Song { clip: page.project.song_length.is_clip() });
  let line = page.progress_line().filter(|_| page.running_here());
  let has_track = page.project.track.is_some();
  panel(ui, panel_rect, "Song", "Each generation is a new take. Earlier takes are kept and can be gone back to.", |ui| {
    changed |= length_choice(ui, &mut page.project.song_length);
    ui.label(small("Lyria is asked for this length and lands near it, not on it. What decides a song's length most is how much there is to sing: after a big change, write the lyrics again on the Idea stage, where the same setting tells the writer how much to write."));
    ui.add_space(6.0);
    ui.checkbox(&mut page.instrumental, "Instrumental (no vocals)");
    ui.label(small("Lyria 3 on your Vertex AI account. A new take starts a new storyboard, since scenes are timed to their song; the old take keeps its own."));
    error_line(ui, page.error.as_deref());
    // Which words the button uses is never in doubt: the Lyrics box as it stands now, and a
    // change since the take in hand is called out.
    let now = page.project.draft();
    let changed_since = page.project.track.as_ref().and_then(|track| track.made_from.as_ref()).map(|made_from| (made_from.lyrics.trim() != now.lyrics.trim(), made_from.style.trim() != now.style.trim()));
    if run_button(ui, Icon::Sparkles, if has_track { "Make another take" } else { "Make the song" }, cost.map(estimate), !busy, line.as_deref()) {
      actions.push(Action::Compose);
    }
    let first_lines: Vec<&str> = now.lyrics.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('[')).take(2).collect();
    match changed_since {
      Some((true, _)) => ui.label(small(&format!("Sings the Lyrics box as it is now, which has changed since this take was made: \"{}\u{2026}\"", first_lines.join(" / ")))),
      Some((false, true)) => ui.label(small("Same words as this take; the music direction has changed since it was made.")),
      Some((false, false)) => ui.label(small("The same words and direction this take was made from; another take is another performance of them.")),
      None if !first_lines.is_empty() => ui.label(small(&format!("Sings the Lyrics box as it is now: \"{}\u{2026}\"", first_lines.join(" / ")))),
      None => ui.label(small("Sings the Lyrics box as it is now.")),
    };
    ui.add_space(10.0);
    if secondary(ui, Icon::Upload, "Import a track", !busy) {
      if let Some(file) = pick_files(&[RefKind::Audio], false).into_iter().next() {
        actions.push(Action::Import(file));
      }
    }
    if let Some(track) = &page.project.track {
      ui.add_space(10.0);
      if secondary(ui, Icon::Folder, "Show the audio file", true) {
        actions.push(Action::Reveal(track.path.clone()));
      }
      ui.label(small("Opens the video's folder, where the song is a file of its own to copy or share."));
    }
    if has_track {
      field(ui, "Vocal stem (optional)");
      ui.label(small(if page.project.vocals.is_some() { "A vocal stem is in place. Lip sync follows it instead of the full mix." } else { "If the app that made your song exports stems, bring the vocal one in: lip sync follows a clean vocal better. Without it, the vocal is separated for you on fal when lip sync first runs." }));
      ui.add_space(6.0);
      if secondary(ui, Icon::Mic, if page.project.vocals.is_some() { "Replace the vocal stem" } else { "Import a vocal stem" }, !busy) {
        if let Some(file) = pick_files(&[RefKind::Audio], false).into_iter().next() {
          actions.push(Action::ImportVocals(file));
        }
      }
    }
    next_button(ui, Stage::Analysis, has_track, actions);
  });
  if changed {
    page.touch(ui);
  }
}

// --- Music Analysis --------------------------------------------------------------------------

fn analysis(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  column(ui, stage, "analysis", |ui| {
    heading(ui, Stage::Analysis, "Your track", "Where the video should breathe, build and hit.");
    let (Some(track), Some(grid)) = (&page.project.track, &page.project.grid) else {
      empty(ui, Icon::Drum, "Not analysed yet", "Analysing finds the beat on your Mac and has Gemini listen for the sections.");
      return;
    };
    let read = &page.project.read;
    card(ui, "Creative read".to_owned(), |ui| {
      if !read.mood.is_empty() {
        ui.label(widgets::heading(&read.mood, 24.0));
        ui.add_space(4.0);
      }
      ui.horizontal_wrapped(|ui| {
        chip(ui, &format!("{:.0} BPM", grid.bpm));
        chip(ui, &format!("{} sections", page.project.sections.len()));
        chip(ui, &format!("{} beats", grid.beats.len()));
        chip(ui, &format_time(grid.duration as f32));
        if !read.genre.is_empty() {
          chip(ui, &read.genre);
        }
      });
      if !read.summary.is_empty() {
        ui.add_space(8.0);
        ui.label(body(&read.summary));
      }
      ui.add_space(10.0);
      waveform::player(ui, ui.id().with("mv-analysis"), env.audio, &file_url(&track.path), Some(grid.duration as f32), false);
    });
    card(ui, "Song structure".to_owned(), |ui| {
      let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), TIMELINE_HEIGHT + 18.0), Sense::hover());
      let lane = Rect::from_min_size(bar.min + vec2(0.0, 18.0), vec2(bar.width(), TIMELINE_HEIGHT));
      let x = |t: f64| lane.left() + lane.width() * (t / grid.duration.max(0.001)).clamp(0.0, 1.0) as f32;
      for section in &page.project.sections {
        let block = Rect::from_min_max(pos2(x(section.start) + 1.0, lane.top()), pos2(x(section.end) - 1.0, lane.bottom()));
        ui.painter().rect_filled(block, theme::RADIUS, energy_colour(section.energy));
        if block.width() > 44.0 {
          ui.painter().with_clip_rect(block).text(block.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, &section.name, FontId::new(11.5, theme::semibold()), theme::INVERT_FG);
        }
        ui.painter().text(pos2(block.left(), bar.top()), Align2::LEFT_TOP, format_time(section.start as f32), FontId::new(10.0, theme::mono()), theme::FAINT);
      }
      // Bar lines under the sections.
      for beat in grid.beats.iter().skip(grid.downbeat % 4).step_by(4) {
        ui.painter().vline(x(*beat), lane.bottom()..=lane.bottom() + 4.0, egui::Stroke::new(1.0, theme::LINE));
      }
      ui.add_space(8.0);
      ui.label(small("Brighter blocks are higher energy and cut faster. The ticks are bar lines; every cut lands on a beat."));
    });
    if !page.project.lines.is_empty() {
      card(ui, "Lyrics, as sung".to_owned(), |ui| {
        for line in &page.project.lines {
          ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format_time(line.time as f32)).size(12.0).family(theme::mono()).color(theme::FAINT));
            ui.label(body(&line.text));
          });
        }
      });
    }
    if let Some(note) = &page.analysis_note {
      ui.label(small(note));
    }
  });
  let line = page.progress_line().filter(|_| page.running_here());
  let analysed = page.project.grid.is_some();
  panel(ui, panel_rect, "Music Analysis", "The beat is found on your Mac, free. Gemini listens to the track for its mood, sections and timed lyrics.", |ui| {
    error_line(ui, page.error.as_deref());
    if run_button(ui, Icon::Drum, if analysed { "Analyse again" } else { "Analyse the track" }, Some(A_CENT.to_owned()), page.project.track.is_some() && !busy, line.as_deref()) {
      actions.push(Action::Analyse);
    }
    next_button(ui, Stage::Style, analysed, actions);
  });
}

// --- Visual Style ----------------------------------------------------------------------------

fn style(page: &mut MusicVideoPage, ui: &mut Ui, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  // While the writer is redoing this stage its reply would replace anything typed.
  let running = page.running_here();
  let mut changed = false;
  column(ui, stage, "style", |ui| {
    heading(ui, Stage::Style, "Visual style", "The look guiding every picture in the film. Click any part to edit it.");
    let Some(visual) = &mut page.project.visual else {
      empty(ui, Icon::Wand, "No style yet", "Say how you want it to look in the panel, or leave that blank and let the writer decide from the track.");
      return;
    };
    if running {
      ui.disable();
    }
    changed |= edit_heading(ui, "mv-style-statement", &mut visual.statement, "The look in one sentence", 20.0);
    if ui.add(egui::Button::new(egui::RichText::new("Work on this with AI").size(12.0).color(theme::MUTED)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
      actions.push(Action::Workshop(Target::Statement));
    }
    ui.add_space(10.0);
    card(ui, "Colour palette".to_owned(), |ui| {
      let mut removed = None;
      for (i, swatch) in visual.palette.iter_mut().enumerate() {
        ui.horizontal(|ui| {
          let (dot, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
          ui.painter().rect(dot, theme::RADIUS, colour(&swatch.hex), theme::hairline(), egui::StrokeKind::Inside);
          changed |= edit_line(ui, &format!("mv-swatch-name-{i}"), &mut swatch.name, "Colour name", body_font(), 220.0);
          changed |= edit_line(ui, &format!("mv-swatch-hex-{i}"), &mut swatch.hex, "#rrggbb", FontId::new(12.5, theme::mono()), 80.0);
          if ui.add(egui::Button::new(small("Remove")).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            removed = Some(i);
          }
        });
      }
      if let Some(i) = removed {
        visual.palette.remove(i);
        changed = true;
      }
      if ui.add(egui::Button::new(small("+ Add a colour")).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        visual.palette.push(Swatch { name: String::new(), hex: "#808080".to_owned() });
        changed = true;
      }
    });
    changed |= edit_card(ui, "Lighting", &mut visual.lighting, 2, Target::Lighting, actions);
    changed |= edit_card(ui, "Texture", &mut visual.texture, 2, Target::Texture, actions);
    let asked = workable_card(ui, "Common style block \u{b7} added to every image and clip".to_owned(), |ui| {
      changed |= ui.add(egui::TextEdit::multiline(&mut visual.block).desired_rows(3).desired_width(f32::INFINITY).frame(egui::Frame::NONE)).changed();
    });
    if asked {
      actions.push(Action::Workshop(Target::StyleBlock));
    }
  });
  let line = page.progress_line().filter(|_| page.running_here());
  let styled = page.project.visual.is_some();
  panel(ui, panel_rect, "Visual Style", "Everything here can be edited. The common style block is what steers every picture; pictures already made keep the look they had.", |ui| {
    field(ui, "Your direction (optional)");
    let before = page.project.direction.clone();
    prompt_field(ui, "mv-direction", &mut page.project.direction, "Gritty black-and-white 1990s rave video in a derelict rail tunnel, harsh single light, heavy grain\u{2026}");
    changed |= before != page.project.direction;
    field(ui, "Frame");
    if let Some(i) = segmented(ui, &["16:9 wide", "9:16 tall"], usize::from(page.project.aspect == Aspect::Tall)) {
      page.project.aspect = if i == 0 { Aspect::Wide } else { Aspect::Tall };
      changed = true;
    }
    writer_choice(ui, &mut page.writer);
    error_line(ui, page.error.as_deref());
    if run_button(ui, Icon::Wand, if styled { "Design it again" } else { "Design the style" }, Some(CENTS.to_owned()), !busy, line.as_deref()) {
      actions.push(Action::Style);
    }
    next_button(ui, Stage::Brief, styled, actions);
  });
  if changed {
    page.touch(ui);
  }
}

// --- Creative Brief --------------------------------------------------------------------------

fn brief(page: &mut MusicVideoPage, ui: &mut Ui, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  // While the writer is redoing this stage its reply would replace anything typed.
  let running = page.running_here();
  let mut changed = false;
  column(ui, stage, "brief", |ui| {
    heading(ui, Stage::Brief, "Creative brief", "The idea connecting your track, the performer and the visual world. Click any part to edit it.");
    let Some(brief) = &mut page.project.brief else {
      empty(ui, Icon::Pencil, "No brief yet", "The writer invents the film's idea, an original performer, a venue and a few signature props.");
      return;
    };
    if running {
      ui.disable();
    }
    changed |= edit_heading(ui, "mv-brief-title", &mut brief.title, "The film's title", 22.0);
    ui.add_space(10.0);
    changed |= edit_card(ui, "Logline", &mut brief.logline, 2, Target::Logline, actions);
    changed |= edit_card(ui, "Core drive", &mut brief.drive, 2, Target::Drive, actions);
    ui.label(label("The story \u{b7} in chapters over the song")).on_hover_text("The scenes are written to this, chapter by chapter, so the film goes somewhere: each chapter leaves the performer in a new place or situation, and a chorus that comes round again shows them further along. Edit a chapter, or add and remove them; the next scene plan follows the new story.");
    if brief.story.is_empty() {
      ui.label(small("No story yet. Add chapters here, or have the writer redo the brief: it writes four or five, laid over the song's sections."));
    }
    let mut removed_chapter = None;
    for (i, chapter) in brief.story.iter_mut().enumerate() {
      changed |= chapter_card(ui, i, chapter, actions);
      if chapter.name.trim().is_empty() && chapter.happens.trim().is_empty() && secondary(ui, Icon::Plus, "Remove this empty chapter", true) {
        removed_chapter = Some(i);
      }
    }
    if let Some(i) = removed_chapter {
      brief.story.remove(i);
      changed = true;
    }
    if secondary(ui, Icon::Plus, "Add a chapter", true) {
      brief.story.push(Chapter::default());
      changed = true;
    }
    ui.add_space(6.0);
    changed |= edit_card(ui, "Director's vision", &mut brief.vision, 3, Target::Vision, actions);
    changed |= edit_card(ui, "Editing strategy", &mut brief.editing, 2, Target::Editing, actions);
    let asked = workable_card(ui, "Visual motifs \u{b7} one per line".to_owned(), |ui| {
      let mut motifs = brief.motifs.join("\n");
      if edit_text(ui, "mv-brief-motifs", &mut motifs, 3) {
        brief.motifs = motifs.split('\n').map(str::to_owned).collect();
        changed = true;
      }
    });
    if asked {
      actions.push(Action::Workshop(Target::Motifs));
    }
    changed |= subject_card(ui, "Character", "character", &mut brief.character, true, Target::Character, actions);
    changed |= subject_card(ui, "Venue", "venue", &mut brief.venue, true, Target::Venue, actions);
    let mut removed = None;
    for (i, prop) in brief.props.iter_mut().enumerate() {
      changed |= subject_card(ui, "Prop", &format!("prop-{i}"), prop, false, Target::Prop(i), actions);
      if prop.name.trim().is_empty() && prop.description.trim().is_empty() && secondary(ui, Icon::Plus, "Remove this empty prop", true) {
        removed = Some(i);
      }
    }
    if let Some(i) = removed {
      brief.props.remove(i);
      changed = true;
    }
    if secondary(ui, Icon::Plus, "Add a prop", true) {
      brief.props.push(Subject::default());
      changed = true;
    }
  });
  if changed {
    // The reference images take the new names and wording, and keep their pictures.
    page.project.follow_edited_brief();
    page.touch(ui);
  }
  let line = page.progress_line().filter(|_| page.running_here());
  let briefed = page.project.brief.is_some();
  panel(ui, panel_rect, "Creative Brief", "Everything here can be edited. The performer, venue and props become the reference images; scenes already written keep their wording until you plan them again.", |ui| {
    writer_choice(ui, &mut page.writer);
    error_line(ui, page.error.as_deref());
    if run_button(ui, Icon::Pencil, if briefed { "Write it again" } else { "Write the brief" }, Some(CENTS.to_owned()), page.project.visual.is_some() && !busy, line.as_deref()) {
      actions.push(Action::Brief);
    }
    next_button(ui, Stage::References, briefed, actions);
  });
}

/// The performer, the venue or a prop, edited in place; returns whether anything changed.
/// One chapter of the story: its name, the sections of the song it spans, and what happens.
fn chapter_card(ui: &mut Ui, index: usize, chapter: &mut Chapter, actions: &mut Vec<Action>) -> bool {
  let mut changed = false;
  let asked = workable_card(ui, format!("Chapter {}", index + 1), |ui| {
    changed |= edit_line(ui, &format!("mv-brief-chapter-{index}-name"), &mut chapter.name, "Name", FontId::new(14.0, theme::semibold()), f32::INFINITY);
    changed |= edit_line(ui, &format!("mv-brief-chapter-{index}-span"), &mut chapter.span, "The sections of the song it covers (Intro and Verse 1)", FontId::new(12.5, egui::FontFamily::Proportional), f32::INFINITY);
    ui.add_space(2.0);
    changed |= edit_text(ui, &format!("mv-brief-chapter-{index}-happens"), &mut chapter.happens, 3);
  });
  if asked {
    actions.push(Action::Workshop(Target::Chapter(index)));
  }
  changed
}

fn subject_card(ui: &mut Ui, title: &str, id: &str, subject: &mut Subject, has_role: bool, target: Target, actions: &mut Vec<Action>) -> bool {
  let mut changed = false;
  let asked = workable_card(ui, title.to_owned(), |ui| {
    changed |= edit_line(ui, &format!("mv-brief-{id}-name"), &mut subject.name, "Name", FontId::new(14.0, theme::semibold()), f32::INFINITY);
    if has_role {
      changed |= edit_line(ui, &format!("mv-brief-{id}-role"), &mut subject.role, if title == "Venue" { "Its mood" } else { "Their role" }, FontId::new(12.5, egui::FontFamily::Proportional), f32::INFINITY);
    }
    ui.add_space(2.0);
    changed |= edit_text(ui, &format!("mv-brief-{id}-description"), &mut subject.description, 3);
  });
  if asked {
    actions.push(Action::Workshop(target));
  }
  changed
}

// --- Reference Images ------------------------------------------------------------------------

fn references(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  let mut changed = false;
  let mut redraw = None;
  let mut upload = None;
  let mut download = None;
  page.reference_changes.resize(page.project.references.len(), String::new());
  let has_sheet = page.project.references.iter().any(|r| r.kind == ReferenceKind::Look && r.image.is_some());
  let has_face = page.project.references.iter().any(|r| r.kind == ReferenceKind::Face && r.image.is_some());
  let face_leads = page.project.leading_face().is_some();
  let mut from_face = None;
  column_wide(ui, stage, "references", |ui| {
    heading(ui, Stage::References, "Reference images", "The performer, the location and the signature details. Every scene is drawn from these, so they stay the same from shot to shot.");
    if page.project.references.is_empty() {
      empty(ui, Icon::Image, "Nothing to draw yet", "Write the creative brief first.");
      return;
    }
    let (columns, width) = grid_columns(ui.available_width(), REFERENCE_MIN_WIDTH);
    let height = width * 0.62;
    for row in 0..page.project.references.len().div_ceil(columns) {
      ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = CARD_GAP;
        for index in row * columns..((row + 1) * columns).min(page.project.references.len()) {
          let reference = &mut page.project.references[index];
          let change = &mut page.reference_changes[index];
          ui.vertical(|ui| {
            ui.set_width(width);
            let (rect, picture) = ui.allocate_exact_size(vec2(width, height), Sense::click());
            thumbnail(ui, rect, env.cache, reference.image.as_deref(), Icon::Image);
            if let Some(image) = reference.image.as_ref().filter(|_| picture.on_hover_text("Double-click to see it full size").double_clicked()) {
              env.requests.push(AppRequest::Preview(file_url(image)));
            }
            if let Some(error) = &reference.error {
              failed_badge(ui, rect, error);
            }
            ui.add_space(6.0);
            // The name has a line to itself, cut short if need be: beside the buttons a long one ran under them.
            ui.add(egui::Label::new(egui::RichText::new(&reference.name).size(14.0).family(theme::semibold()).color(theme::INK)).truncate()).on_hover_text(&reference.name);
            ui.horizontal(|ui| {
              let kind = match (reference.kind, face_leads) {
                (ReferenceKind::Face, true) => format!("{} \u{b7} leads", kind_title(reference.kind)),
                (ReferenceKind::Look, true) => format!("{} \u{b7} from the face", kind_title(reference.kind)),
                (kind, _) => kind_title(kind).to_owned(),
              };
              ui.label(egui::RichText::new(kind).size(11.0).family(theme::mono()).color(theme::FAINT));
              ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                  let draw_tip = match (reference.kind, has_sheet) {
                    (ReferenceKind::Face, true) => "Draw the head shot from the performer's picture, so it is the same person",
                    (ReferenceKind::Face, false) => "Upload a head shot here, or draw or upload the performer's picture first and the head shot is made from it",
                    (ReferenceKind::Look, _) if face_leads => "Draw the performer's three poses again from the head shot",
                    _ => "Draw this one again from its description",
                  };
                  // Without the sheet a head shot would be someone new.
                  let can_draw = reference.kind != ReferenceKind::Face || has_sheet;
                  if ui.add_enabled_ui(can_draw, |ui| widgets::ghost(ui, Icon::RotateCw, None, draw_tip, false).clicked()).inner {
                    redraw = Some(index);
                  }
                  // The other direction: the sheet drawn from a head shot that is there.
                  if reference.kind == ReferenceKind::Look && has_face && !face_leads && widgets::ghost(ui, Icon::User, None, "Draw the three poses from the head shot, so the sheet is that person. The head shot then leads.", false).clicked() {
                    from_face = Some(index);
                  }
                  if widgets::ghost(ui, Icon::Upload, None, "Upload a picture: your own, or this one after editing it elsewhere", false).clicked() {
                    upload = Some(index);
                  }
                  if reference.image.is_some() && widgets::ghost(ui, Icon::Download, None, "Save a copy of this picture to edit in another app", false).clicked() {
                    download = Some(index);
                  }
                });
              });
            });
            if ui.add_enabled(!busy, egui::Button::new(egui::RichText::new("Work on this with AI").size(12.0).color(theme::MUTED)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Talk this description through with the writer, then put the result back here").clicked() {
              actions.push(Action::Workshop(Target::Reference(index)));
            }
            changed |= ui.add(egui::TextEdit::multiline(&mut reference.description).id_salt(("mv-reference", index)).desired_rows(3).desired_width(width).font(FontId::new(12.5, egui::FontFamily::Proportional))).changed();
            // Changing the picture itself, rather than drawing a new one from the description.
            if reference.image.is_some() {
              ui.add_space(4.0);
              ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(change).id_salt(("mv-reference-change", index)).desired_width(width - 44.0).font(FontId::new(12.5, egui::FontFamily::Proportional)).hint_text(egui::RichText::new("Change it: a longer coat\u{2026}").color(theme::FAINT)));
                ui.add_enabled_ui(!busy && !change.trim().is_empty(), |ui| {
                  if widgets::ghost(ui, Icon::Wand, None, "Change the picture as written, keeping the rest", false).clicked() {
                    actions.push(Action::ChangeReference(index, std::mem::take(change)));
                  }
                });
              });
            }
          });
        }
      });
      ui.add_space(CARD_GAP);
    }
  });
  if changed {
    // The brief follows its references' wording: scenes are drawn from both.
    page.project.follow_edited_references();
    page.touch(ui);
  }
  if let Some(index) = redraw {
    actions.push(Action::References(vec![index]));
  }
  if let Some(index) = from_face {
    actions.push(Action::SheetFromFace(index));
  }
  if let Some(index) = download {
    let reference = &page.project.references[index];
    let extension = reference.image.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()).unwrap_or("png");
    let name = format!("{}.{extension}", reference.name.trim().replace(['/', '\\', ':'], "-"));
    if let Some(to) = rfd::FileDialog::new().set_file_name(&name).save_file() {
      actions.push(Action::DownloadReference(index, to));
    }
  }
  if let Some(file) = upload.and_then(|_| pick_files(&[RefKind::Image], false).into_iter().next()) {
    actions.push(Action::UploadReference(upload.unwrap_or_default(), file));
  }
  let missing: Vec<usize> = page.project.references.iter().enumerate().filter(|(_, r)| r.image.is_none()).map(|(i, _)| i).collect();
  // A head shot that leads is the performer's own picture: drawing everything leaves it be.
  let all: Vec<usize> = (0..page.project.references.len()).filter(|index| !(face_leads && page.project.references[*index].kind == ReferenceKind::Face)).collect();
  let all_count = all.len();
  let targets = if missing.is_empty() { all } else { missing };
  let cost = env.backend.estimate_song(&SongEstimate::Stills { count: targets.len(), pro: page.pro(), large: false });
  let line = page.progress_line().filter(|_| page.running_here());
  let any = page.project.references.iter().any(|r| r.image.is_some());
  let pro = page.pro();
  panel(ui, panel_rect, "Reference Images", "For each one: draw it from its description, work on the description with AI, write a change to the picture, or save the picture, edit it in another app and upload it back to the same card. The performer has two pictures, the three-pose sheet and the Face head shot for close-ups, and either can be made from the other: draw the head shot from the sheet, or upload a head shot and the sheet is drawn from it. Names, and adding or removing props, are on the Creative Brief.", |ui| {
    picture_model(ui, pro);
    error_line(ui, page.error.as_deref());
    let label = if any && targets.len() == all_count { format!("Draw all {} again", targets.len()) } else { format!("Draw {} image{}", targets.len(), plural(targets.len())) };
    if run_button(ui, Icon::Image, &label, cost.map(estimate), !targets.is_empty() && !busy, line.as_deref()) {
      actions.push(Action::References(targets.clone()));
    }
    stop_button(ui, page.running_here(), actions);
    ui.label(small("Scenes can be drawn without reference images, from the descriptions alone, but the performer will drift from shot to shot."));
    next_button(ui, Stage::Scenes, page.project.brief.is_some(), actions);
  });
}

// --- Scenes ----------------------------------------------------------------------------------

fn scenes(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  let quality = page.quality();
  column_wide(ui, stage, "scenes", |ui| {
    heading(ui, Stage::Scenes, "Scene planning", "The film cut into scenes on the beat, each with its opening frame. Click one to edit it, double-click to see it full size, and Cmd-click or Shift-click to select several and redraw them together.");
    if page.project.shots.is_empty() {
      empty(ui, Icon::Film, "No scenes yet", "Planning cuts the song into scenes on its beats and has the writer describe each one.");
      return;
    }
    scene_grid(page, ui, env.cache, env.requests, false);
  });
  let slots = page.project.grid.as_ref().map_or(0, |grid| plan::slots(grid, &page.project.sections, page.project.pace).len());
  // The final pass redraws the stills the draft settled on; the draft draws whatever is missing.
  let drawable = |shot: &&crate::backend::local::song::project::Shot| !shot.image.trim().is_empty() && (quality == Quality::Draft || shot.draft.still.is_some());
  // Due: no still yet, or (in the final pass) one redrawn from a draft that has changed since.
  let all: Vec<usize> = page.project.shots.iter().enumerate().filter(|(_, s)| drawable(s)).map(|(i, _)| i).collect();
  let mut missing: Vec<usize> = super::plan_frames(&page.project.shots, &all, quality, Frames::Due).iter().map(|frame| frame.index).collect();
  missing.dedup();
  let stale_stills = page.project.lineage(quality).stills_stale;
  let only_missing = !missing.is_empty();
  let targets = if only_missing { missing } else { all };
  let (pro, large) = (page.pro(), quality == Quality::Final);
  // A scene is up to two pictures: its opening frame, and its ending frame drawn after it.
  let frames = if only_missing { Frames::Due } else { Frames::Both };
  let (openings, endings) = super::frame_count(&page.project.shots, &targets, quality, frames);
  let pictures = openings + endings;
  let cost = env.backend.estimate_song(&SongEstimate::Stills { count: pictures, pro, large });
  // The scenes picked together in the grid, less any that can't be drawn in this pass.
  page.picked.retain(|i| *i < page.project.shots.len());
  let chosen: Vec<usize> = page.picked.iter().copied().filter(|i| drawable(&&page.project.shots[*i])).collect();
  // In the draft pass, picked stills can be redrawn with the better model the final pass uses.
  let can_better = quality == Quality::Draft;
  let better = can_better && page.better_redraw;
  let chosen_frames = super::frame_count(&page.project.shots, &chosen, quality, Frames::Both);
  let chosen_cost = env.backend.estimate_song(&SongEstimate::Stills { count: chosen_frames.0 + chosen_frames.1, pro: pro || better, large });
  let one = env.backend.estimate_song(&SongEstimate::Stills { count: 1, pro: pro || better, large });
  let mut clear_picked = false;
  let line = page.progress_line().filter(|_| page.running_here());
  let planned = !page.project.shots.is_empty();
  let drawn = page.project.shots.iter().any(|s| s.has_still());
  let sung = page.project.shots.iter().filter(|s| s.sing).count();
  let fal = env.backend.fal_connected();
  let mut changed = false;
  panel(ui, panel_rect, "Scenes", "Planning again starts a new storyboard; the one it replaces is kept under Earlier plans. To change one scene, open it and use \"Write this scene again\".", |ui| {
    field(ui, "Pace");
    if let Some(i) = segmented(ui, &Pace::ALL.map(Pace::label), Pace::ALL.iter().position(|p| *p == page.project.pace).unwrap_or(1)) {
      page.project.pace = Pace::ALL[i];
      changed = true;
    }
    ui.label(small(&format!("{slots} scenes at this pace. Faster pacing means more scenes, so more stills and clips to pay for.")));
    field(ui, "Lip sync");
    changed |= ui.checkbox(&mut page.project.lip_sync, "The performer sings on camera").changed();
    ui.label(small(&lip_sync_note(page.project.lip_sync, fal, planned, sung)));
    writer_choice(ui, &mut page.writer);
    error_line(ui, page.error.as_deref());
    if run_button(ui, Icon::List, if planned { "Plan again" } else { "Plan the scenes" }, Some(A_CENT.to_owned()), page.project.brief.is_some() && page.project.grid.is_some() && !busy, None) {
      actions.push(Action::Plan);
    }
    // Pictures from before earlier plans were kept are still in the folder.
    let unpictured = page.project.shots.iter().any(|shot| !shot.image.trim().is_empty() && shot.draft.still.is_none());
    if planned && unpictured && !page.project.plan_versions.iter().any(|plan| plan.shots.iter().any(|shot| shot.draft.still.is_some())) {
      ui.add_space(8.0);
      if secondary(ui, Icon::Image, "Bring back drawn pictures", !busy) {
        actions.push(Action::Reattach);
      }
      ui.label(small("Stills and clips drawn before a plan replaced the storyboard are still in the video's folder. This gives each scene the newest ones of its number, so they can be kept or redrawn one by one."));
    }
    if !page.project.plan_versions.is_empty() {
      ui.add_space(14.0);
      earlier_plans(page, ui, busy, actions);
    }
    let without_ending = page.project.scenes_without_ending().len();
    if without_ending > 0 {
      ui.add_space(8.0);
      if secondary(ui, Icon::Sparkles, &format!("Write the missing ending frame{} ({without_ending})", plural(without_ending)), !busy && page.project.brief.is_some()) {
        actions.push(Action::Endings);
      }
      ui.label(small("Every scene is filmed from an opening frame to an ending frame. The writer describes the ending of each scene that has none."));
    }
    if planned {
      field(ui, &format!("Stills \u{b7} {} pass", quality.label().to_lowercase()));
      picture_model(ui, pro);
      let label = match (quality, only_missing) {
        (Quality::Draft, true) => format!("Draw {pictures} still{}", plural(pictures)),
        (Quality::Draft, false) => format!("Draw all {pictures} again"),
        (Quality::Final, true) => format!("Redraw {pictures} still{}", plural(pictures)),
        (Quality::Final, false) => format!("Redraw all {pictures} again"),
      };
      if run_button(ui, Icon::Image, &label, cost.map(estimate), pictures > 0 && !busy, line.as_deref()) {
        actions.push(Action::Stills(targets.clone(), false, frames));
      }
      if endings > 0 {
        ui.label(small(&format!("{openings} opening frame{} and {endings} ending frame{}, across {} scene{}. Each ending is drawn after its opening, to match it.", plural(openings), plural(endings), targets.len(), plural(targets.len()))));
      }
      if only_missing && stale_stills > 0 {
        ui.label(small(&format!("{stale_stills} of these {} out of date: the draft still {} redrawn after the final one was made.", if stale_stills == 1 { "is" } else { "are" }, if stale_stills == 1 { "was" } else { "were" })));
      }
      if quality == Quality::Final && targets.is_empty() {
        ui.label(small("The final pass redraws draft stills. Draw them in the Draft pass first."));
      }
      stop_button(ui, page.running_here(), actions);
    }
    if can_better && (!page.picked.is_empty() || page.selected.is_some()) {
      field(ui, "Redraw with");
      ui.checkbox(&mut page.better_redraw, "The better model (Nano Banana Pro)").on_hover_text("Holds the performer's likeness better than the draft's faster model, at about twice the price per still. Applies to the redraw buttons below, not to drawing the whole storyboard.");
    }
    if !page.picked.is_empty() {
      field(ui, &format!("{} scene{} selected", page.picked.len(), plural(page.picked.len())));
      if run_button(ui, Icon::RotateCw, &format!("Redraw {} selected ({} still{})", chosen.len(), chosen_frames.0 + chosen_frames.1, plural(chosen_frames.0 + chosen_frames.1)), chosen_cost.map(estimate), !busy && !chosen.is_empty(), None) {
        actions.push(Action::Stills(chosen.clone(), better, Frames::Both));
      }
      if chosen.len() < page.picked.len() {
        ui.label(small("Some of the selected scenes have no draft still or no description yet, so they are left out."));
      }
      // The transition, for several scenes at once: a run of selected scenes becomes one take.
      ui.horizontal(|ui| {
        if secondary(ui, Icon::Link, "Flow together", true) {
          let picked = page.picked.clone();
          for index in picked.iter().filter(|index| **index > 0 && picked.contains(&(**index - 1))) {
            if let Some(shot) = page.project.shots.get_mut(*index) {
              shot.flows = true;
              changed = true;
            }
          }
        }
        if secondary(ui, Icon::X, "Cut between", true) {
          for index in &page.picked {
            if let Some(shot) = page.project.shots.get_mut(*index) {
              shot.flows = false;
              changed = true;
            }
          }
        }
      });
      ui.label(small("Flow together joins each selected scene to the selected scene before it: it opens on that scene's ending frame, as one continuous take."));
      if secondary(ui, Icon::X, "Clear the selection", true) {
        clear_picked = true;
      }
    }
    if let Some(index) = page.selected.filter(|i| *i < page.project.shots.len()) {
      let lip_sync = page.project.lip_sync;
      // A scene can flow on from the one before only if that one has an ending frame to hand on.
      let can_flow = index > 0 && page.project.shots[index - 1].wants_ending();
      let shot = &mut page.project.shots[index];
      field(ui, &format!("Scene {} \u{b7} {}", index + 1, shot.slot.section));
      if !shot.slot.lyric.is_empty() {
        ui.label(small(&format!("Sung: {}", shot.slot.lyric)));
      }
      let before = (shot.image.clone(), shot.motion.clone(), shot.sing, shot.ending.clone(), shot.skip_ending, shot.flows, shot.story.clone());
      ui.label(label("In the story")).on_hover_text("What this scene adds to the story that no earlier scene has shown. The writer fills it in from the brief's chapters; it is kept with the scene and goes to the writer when the scene is written again.");
      prompt_field(ui, "mv-scene-story", &mut shot.story, "What this scene adds: a new action, place, prop or change in the performer's situation");
      ui.add_space(6.0);
      if index > 0 {
        ui.label(label("Transition into this scene")).on_hover_text("Cut: the scene starts on its own opening frame. Flow: it carries on from the scene before as one continuous take, opening on that scene's ending frame, so several scenes can run together as a longer sequence. The writer suggests which scenes flow; change any of them here.");
        ui.horizontal(|ui| {
          ui.radio_value(&mut shot.flows, false, "Cut");
          ui.add_enabled_ui(can_flow || shot.flows, |ui| ui.radio_value(&mut shot.flows, true, format!("Flow on from scene {index}")));
        });
        if shot.flows && can_flow {
          ui.label(small(&format!("Opens on scene {index}'s ending frame, so no opening frame is drawn for this one. Redrawing that ending redraws this scene's start.")));
        } else if shot.flows {
          ui.label(small(&format!("Scene {index} has its ending frame switched off, so there is nothing to flow on from: this scene cuts until it is switched back on.")));
        } else if !can_flow {
          ui.label(small(&format!("To flow, scene {index} needs its ending frame switched on.")));
        }
        ui.add_space(6.0);
      }
      ui.label(label(if shot.flows && can_flow { "Opening frame (the ending of the scene before; kept for when the scene cuts)" } else { "Opening frame" }));
      prompt_field(ui, "mv-scene-image", &mut shot.image, "Who or what is in the frame, the framing, the place and the light");
      ui.add_space(6.0);
      ui.label(label("What moves"));
      prompt_field(ui, "mv-scene-motion", &mut shot.motion, "The performer's movement and the camera's");
      ui.add_space(6.0);
      ui.label(label("Ending frame")).on_hover_text("Where the shot lands. It is drawn from the reference images to match the opening frame, and the clip is filmed from one frame to the other, so the video model can't make up where it ends. The writer describes one for every scene; edit it here. If you empty it, use \"Write the missing ending frames\" to have it written again.");
      prompt_field(ui, "mv-scene-ending", &mut shot.ending, "Where the shot lands: the framing the camera arrives at, and where the performer is");
      let mut draw_ending = !shot.skip_ending;
      ui.checkbox(&mut draw_ending, "Draw the ending frame and film to it").on_hover_text("On for every scene. Turn it off for a scene to leave its ending undrawn: the clip is then filmed from the opening frame alone and the video model decides where it ends. The description is kept.");
      shot.skip_ending = !draw_ending;
      if lip_sync {
        ui.add_space(6.0);
        ui.checkbox(&mut shot.sing, "The performer sings this scene (lip-synced)").on_hover_text("Works best as a close-up with the face towards the camera and the mouth in view");
      }
      changed |= before != (shot.image.clone(), shot.motion.clone(), shot.sing, shot.ending.clone(), shot.skip_ending, shot.flows, shot.story.clone());
      let flowing = shot.flows && can_flow;
      if let Some(error) = &shot.error {
        error_line(ui, Some(error));
      }
      // What a redraw overtakes, said before it is done.
      let take = shot.take(quality);
      let downstream = match (take.clip.is_some(), take.synced.is_some(), quality == Quality::Draft && shot.finished.still.is_some()) {
        (false, _, false) => None,
        (false, _, true) => Some("its final still"),
        (true, false, false) => Some("its clip"),
        (true, true, false) => Some("its clip and lip sync"),
        (true, false, true) => Some("its clip and its final still"),
        (true, true, true) => Some("its clip, lip sync and final still"),
      };
      if quality == Quality::Final && shot.still_stale() {
        ui.label(egui::RichText::new("This final still is out of date: its draft was redrawn since.").size(12.0).color(theme::BADGE_BETA));
      }
      if let Some(downstream) = downstream {
        ui.label(small(&format!("Redrawing this still puts {downstream} out of date. They stay until you make them again, and the left rail keeps count.")));
      }
      // One scene written again by the writer, with the rest of the film untouched.
      ui.add_space(6.0);
      field(ui, "Write this scene again");
      prompt_field(ui, "mv-scene-note", &mut page.scene_note, "What you want from it, if anything: closer, calmer, no microphone\u{2026}");
      if run_button(ui, Icon::Sparkles, "Write this scene again", Some(A_CENT.to_owned()), !busy && page.project.brief.is_some(), None) {
        actions.push(Action::PlanScene(index));
      }
      ui.label(small("Keeps every other scene as it is. This scene's pictures stay until you redraw them."));
      let shot = &mut page.project.shots[index];
      let can_draw = !flowing && !shot.image.trim().is_empty() && (quality == Quality::Draft || shot.draft.still.is_some());
      if run_button(ui, Icon::RotateCw, if quality == Quality::Final { "Redraw this still" } else { "Draw this still" }, one.map(estimate), !busy && can_draw, None) {
        actions.push(Action::Stills(vec![index], better, Frames::Opening));
      }
      if shot.wants_ending() {
        // The ending frame is drawn beside the opening still, so it needs one; the final pass
        // redraws the draft's ending.
        let take = shot.take(quality);
        let (has_opening, has_draft) = (take.still.is_some(), quality == Quality::Draft || shot.draft.end_still.is_some());
        let state = match (take.end_still.is_some(), shot.end_stale(quality), has_opening, has_draft) {
          (_, _, false, _) if flowing => "Draw the ending frame of the scene before first: this scene opens on it.",
          (_, _, false, _) => "Draw the opening still first: the ending frame is drawn to match it.",
          (_, _, _, false) => "The final pass redraws the draft's ending frame. Draw it in the Draft pass first.",
          (true, true, ..) => "The ending frame is out of date: the opening still, or its draft, was redrawn since.",
          (true, false, ..) => "The ending frame is drawn. The clip is filmed from the opening frame to it.",
          (false, ..) => "The ending frame isn't drawn yet. The clip waits for it.",
        };
        ui.label(small(state));
        let label = if take.end_still.is_some() { "Redraw the ending frame" } else { "Draw the ending frame" };
        if run_button(ui, Icon::RotateCw, label, one.map(estimate), !busy && has_opening && has_draft, None) {
          actions.push(Action::Stills(vec![index], better, Frames::Ending));
        }
      }
      ui.add_space(14.0);
      scene_versions(page, ui, env.cache, index, busy, actions);
    }
    next_button(ui, Stage::Shots, drawn, actions);
  });
  if clear_picked {
    page.picked.clear();
  }
  if changed {
    page.touch(ui);
  }
}

/// What the lip-sync setting means right now, and what it still needs.
fn lip_sync_note(on: bool, fal_connected: bool, planned: bool, sung: usize) -> String {
  match (on, fal_connected, planned) {
    (false, _, _) => "Off: the writer keeps to movement and cutaways, with no one mouthing words.".to_owned(),
    (true, false, _) => "Lip sync runs on fal, which isn't connected. Add your fal API key in Settings, then come back.".to_owned(),
    (true, true, false) => "The writer will mark the scenes the performer sings, framed so the sync holds.".to_owned(),
    (true, true, true) if sung == 0 => "No scene is marked as sung yet. Plan again so the writer picks them, or tick scenes yourself.".to_owned(),
    (true, true, true) => format!("{sung} scene{} marked as sung. Their clips are lip-synced on the Shots stage.", plural(sung)),
  }
}

// --- Shots -----------------------------------------------------------------------------------

fn shots(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  // Clips and a lip sync can run side by side: Veo makes one, fal the other.
  let (can_clip, can_sync) = (page.can_make_clips(), page.can_sync());
  let sync_line = page.sync_line();
  let quality = page.quality();
  let selected_clip = page.selected.and_then(|i| page.project.shots.get(i)).and_then(|s| s.take(quality).best_clip().cloned());
  let mut grid_area = stage;
  if let Some(clip) = &selected_clip {
    // The picked scene's clip plays above the grid.
    let screen = Rect::from_min_max(stage.min, pos2(stage.right(), stage.top() + (stage.height() * 0.45).min(360.0))).shrink(12.0);
    play(page, ui, screen, clip);
    grid_area = Rect::from_min_max(pos2(stage.left(), screen.bottom()), stage.max);
  }
  column_wide(ui, grid_area, "shots", |ui| {
    heading(ui, Stage::Shots, "Video clips", "Veo animates each scene from its still, silent, a little longer than its slot; the final cut trims it to the beat.");
    scene_grid(page, ui, env.cache, env.requests, true);
  });
  let whole = page.whole_clips_of();
  let with_still = page.project.shots.iter().filter(|s| s.take(quality).still.is_some()).count();
  // Due: a still with no clip, or with a clip filmed before the still was redrawn.
  let missing: Vec<usize> = page.project.shots.iter().enumerate().filter(|(_, s)| s.clip_due(quality)).map(|(i, _)| i).collect();
  let lineage = page.project.lineage(quality);
  let all: Vec<usize> = page.project.shots.iter().enumerate().filter(|(_, s)| s.clip_ready(quality)).map(|(i, _)| i).collect();
  let only_missing = !missing.is_empty();
  let targets = if only_missing { missing } else { all };
  let (tier, resolution) = (page.tier(), page.resolution().to_owned());
  let seconds = page.project.seconds_to_generate(quality, only_missing, whole);
  let cost = env.backend.estimate_song(&SongEstimate::Clips { seconds, tier, resolution: resolution.clone() });
  let line = page.progress_line().filter(|_| page.running_here());
  let made = page.project.shots.iter().filter(|s| s.take(quality).clip.is_some()).count();
  // Lip sync: the sung scenes that have a clip, and whether the vocal still has to be separated.
  let lip_sync = page.project.lip_sync;
  let fal = env.backend.fal_connected();
  let (unsynced, unsynced_seconds) = page.project.scenes_to_sync(quality, true);
  let (syncable, syncable_seconds) = page.project.scenes_to_sync(quality, false);
  let sync_missing = !unsynced.is_empty();
  let (sync_targets, sync_seconds) = if sync_missing { (unsynced, unsynced_seconds) } else { (syncable, syncable_seconds) };
  let separate_seconds = if page.project.vocals.is_some() { 0.0 } else { page.project.grid.as_ref().map_or(0.0, |g| g.duration) };
  let sync_cost = env.backend.estimate_song(&SongEstimate::LipSync { seconds: sync_seconds, pro: page.pro(), separate_seconds });
  let pass = page.pass();
  let mut sing_toggled = None;
  panel(ui, panel_rect, "Shots", "The most expensive stage: check the estimate before you run it. Try a few scenes first by picking one and making just its clip.", |ui| {
    field(ui, &format!("Model \u{b7} {} pass", quality.label().to_lowercase()));
    if let Some(i) = segmented(ui, &TIERS.map(|tier| tier.label()), page.tier[pass]) {
      page.tier[pass] = i;
    }
    field(ui, "Resolution");
    if let Some(i) = segmented(ui, &RESOLUTIONS, page.resolution[pass]) {
      page.resolution[pass] = i;
    }
    ui.label(small(if whole.is_some() { "Veo makes 1080p only as 8-second clips, so every scene costs 8 seconds whatever its length." } else { "Clips are 4, 6 or 8 seconds: the shortest that covers the scene." }));
    ui.add_space(4.0);
    ui.label(small(&format!("{made} of {with_still} clips made \u{b7} {seconds} s of video to generate")));
    if lineage.clips_stale > 0 {
      ui.label(egui::RichText::new(format!("{} clip{} out of date: the still was redrawn after the clip was filmed. The button below makes {} again.", lineage.clips_stale, if lineage.clips_stale == 1 { " is" } else { "s are" }, if lineage.clips_stale == 1 { "it" } else { "them" })).size(12.0).color(theme::BADGE_BETA));
    }
    if lineage.syncs_stale > 0 {
      ui.label(egui::RichText::new(format!("{} lip sync{} out of date: the clip was remade, or its still redrawn, since.", lineage.syncs_stale, if lineage.syncs_stale == 1 { " is" } else { "s are" })).size(12.0).color(theme::BADGE_BETA));
    }
    if with_still == 0 && quality == Quality::Final {
      ui.label(small("Final clips are filmed from final stills. Redraw the stills on the Scenes stage first."));
    }
    error_line(ui, page.error.as_deref());
    let label = if only_missing { format!("Make {} clip{}", targets.len(), plural(targets.len())) } else { format!("Make all {} again", targets.len()) };
    if run_button(ui, Icon::Video, &label, cost.map(estimate), !targets.is_empty() && can_clip, line.as_deref()) {
      actions.push(Action::Clips(targets.clone()));
    }
    stop_button(ui, page.running_here(), actions);
    if lip_sync {
      field(ui, "Lip sync");
      let note = match (fal, sync_targets.is_empty()) {
        (false, _) => "Lip sync runs on fal, which isn't connected. Add your fal API key in Settings.".to_owned(),
        (true, true) => "No sung scene has a clip yet. Make the clips first.".to_owned(),
        (true, false) => format!("{} sung scene{}, {sync_seconds:.0} s in all. The mouth is redrawn to the vocal{}; expect to redo a few.", sync_targets.len(), plural(sync_targets.len()), if separate_seconds > 0.0 { ", which is separated from the track first" } else { "" }),
      };
      // Sung scenes are filmed first; the sync opens once the last of them is in.
      let filming = page.sung_being_filmed();
      let note = if fal && filming > 0 { format!("Veo is filming {filming} sung scene{} first. Lip sync opens as soon as {} in, and can run while the other clips are made.", plural(filming), if filming == 1 { "it is" } else { "they are" }) } else { note };
      ui.label(small(&note));
      let label = match (sync_targets.is_empty(), sync_missing) {
        (true, _) => "Lip-sync sung scenes".to_owned(),
        (false, true) => format!("Lip-sync {} scene{}", sync_targets.len(), plural(sync_targets.len())),
        (false, false) => format!("Lip-sync all {} again", sync_targets.len()),
      };
      // Nothing to sync, nothing to price.
      let price = sync_cost.filter(|_| !sync_targets.is_empty()).map(estimate);
      if run_button(ui, Icon::Mic, &label, price, fal && !sync_targets.is_empty() && can_sync && filming == 0, sync_line.as_deref()) {
        actions.push(Action::LipSync(sync_targets.clone()));
      }
      if sync_line.is_some() && widgets::button(ui, Some(Icon::X), "Stop the lip sync", widgets::Kind::Secondary, 0.0, 30.0).clicked() {
        actions.push(Action::StopSync);
      }
    }
    if let Some(index) = page.selected.filter(|i| *i < page.project.shots.len()) {
      let shot = &mut page.project.shots[index];
      field(ui, &format!("Scene {} \u{b7} {:.1} s", index + 1, shot.slot.seconds()));
      ui.label(body(&shot.motion));
      if !shot.slot.lyric.is_empty() {
        ui.label(small(&format!("Sung: {}", shot.slot.lyric)));
      }
      // Marking a scene as sung here saves a trip back to the Scenes stage.
      if ui.checkbox(&mut shot.sing, "The performer sings this scene (lip-synced)").on_hover_text("Works best as a close-up with the face towards the camera and the mouth in view").changed() {
        sing_toggled = Some(shot.sing);
      }
      let shot = &page.project.shots[index];
      let take = shot.take(quality);
      // The scene's lineage: still, then clip, then lip sync.
      let stale = |ui: &mut Ui, text: &str| ui.label(egui::RichText::new(text).size(12.0).color(theme::BADGE_BETA));
      if shot.wants_ending() {
        if shot.clip_ready(quality) {
          ui.label(small("Filmed from its opening frame to its ending frame."));
        } else if take.still.is_some() {
          stale(ui, "This scene asks for an ending frame that isn't drawn yet. Draw it on the Scenes stage, then make the clip.");
        }
      }
      if shot.clip_stale(quality) {
        stale(ui, "This clip is out of date: the still was redrawn after it was filmed. Make the clip again to match.");
      }
      if shot.sync_stale(quality) && !shot.clip_stale(quality) {
        stale(ui, "This lip sync is out of date: the clip was remade since. Lip-sync it again.");
      }
      if shot.sing {
        ui.label(small(match (take.synced.is_some(), take.clip.is_some()) {
          (true, _) => "Sung and lip-synced.",
          (false, true) => "Sung: not lip-synced yet. A clip made before the scene was marked as sung wasn't filmed for singing; it can be synced as it is, but making the clip again first gives a face turned to the camera with the mouth moving.",
          (false, false) => "Sung: make the clip, then lip-sync it.",
        }));
      }
      if let Some(error) = &shot.clip_error {
        error_line(ui, Some(error));
      }
      let clip_seconds = u32::from(whole.unwrap_or_else(|| plan::clip_seconds(shot.slot.seconds())));
      let one = env.backend.estimate_song(&SongEstimate::Clips { seconds: clip_seconds, tier, resolution: resolution.clone() });
      if run_button(ui, Icon::RotateCw, if take.clip.is_some() { "Make this clip again" } else { "Make this clip" }, one.map(estimate), can_clip && shot.clip_ready(quality), None) {
        actions.push(Action::Clips(vec![index]));
      }
      if shot.sing && take.clip.is_some() {
        let one_sync = env.backend.estimate_song(&SongEstimate::LipSync { seconds: shot.slot.seconds(), pro: quality == Quality::Final, separate_seconds });
        if run_button(ui, Icon::Mic, if take.synced.is_some() { "Lip-sync this scene again" } else { "Lip-sync this scene" }, one_sync.map(estimate), fal && can_sync, None) {
          actions.push(Action::LipSync(vec![index]));
        }
      }
    }
    next_button(ui, Stage::Final, page.project.shots.iter().any(|s| s.has_clip()), actions);
  });
  if let Some(sung) = sing_toggled {
    // A sung scene turns the video's lip sync on; the last one unticked leaves it as it was.
    page.project.lip_sync |= sung;
    page.touch(ui);
  }
}

// --- Final Video -----------------------------------------------------------------------------

fn final_video(page: &mut MusicVideoPage, ui: &mut Ui, env: &mut Env<'_>, stage: Rect, panel_rect: Rect, actions: &mut Vec<Action>) {
  let busy = page.busy();
  let quality = page.quality();
  match page.project.cut.clone() {
    Some(cut) => play(page, ui, stage.shrink(12.0), &cut),
    None => column(ui, stage, "final", |ui| {
      heading(ui, Stage::Final, "Final video", "Every clip trimmed to its scene, joined in order and laid under the song.");
      empty(ui, Icon::Film, "Not cut yet", "Cutting runs on your Mac with FFmpeg and costs nothing, so cut as often as you like.");
    }),
  }
  let total = page.project.shots.len();
  let sources = page.project.cut_sources(quality);
  let (own_clips, borrowed, stills_held, blank) = (sources.own_clips, sources.borrowed_clips, sources.stills, sources.missing);
  // Whether the film on screen is what this pass would cut now, and which pass it was cut in.
  let current = page.project.cut_is_current(quality);
  let cut_in = page.project.cut_of.as_ref().map(|made| made.quality);
  let has_cut = page.project.cut.is_some();
  let can_edit = page.film().is_some();
  let unsynced = page.project.scenes_to_sync(quality, true).0.len();
  let line = page.progress_line().filter(|_| page.running_here());
  let mut changed = false;
  let pass = page.pass();
  let _ = env;
  panel(ui, panel_rect, "Final Video", "The film is saved to your library, where it can go on to FilmCraft or Edit Video.", |ui| {
    field(ui, &format!("{} pass", quality.label()));
    let warn = |ui: &mut Ui, text: &str| ui.label(egui::RichText::new(text).size(12.0).color(theme::BADGE_BETA));
    match (quality, borrowed) {
      (_, 0) => {
        ui.label(small(&format!("{own_clips} of {total} scenes have a clip from this pass.")));
      },
      // A final film that is partly draft clips looks like the draft, so it is said loudly.
      (Quality::Final, _) => {
        warn(ui, &format!("Only {own_clips} of {total} scenes have a final clip, and {borrowed} would use their draft clip instead, so the film would not be full quality. Make the final clips on the Shots stage first."));
      },
      (Quality::Draft, _) => {
        ui.label(small(&format!("{own_clips} of {total} scenes have a draft clip; {borrowed} will use their final clip.")));
      },
    }
    if sources.stale_clips > 0 {
      ui.add_space(6.0);
      warn(ui, &format!("{} clip{} out of date: the still was redrawn after the clip was filmed. Make {} again on the Shots stage, or cut anyway to use {} as {}.", sources.stale_clips, if sources.stale_clips == 1 { " is" } else { "s are" }, if sources.stale_clips == 1 { "it" } else { "them" }, if sources.stale_clips == 1 { "it" } else { "them" }, if sources.stale_clips == 1 { "it is" } else { "they are" }));
    }
    if has_cut {
      ui.add_space(6.0);
      match (current, cut_in) {
        (Some(true), _) => {
          ui.label(small(&format!("The film on screen is up to date: cut in the {} pass from what is here now.", quality.label().to_lowercase())));
        },
        (Some(false), Some(made_in)) if made_in != quality => {
          warn(ui, &format!("The film on screen was cut in the {} pass. Cut it again to make it from the {} pass.", made_in.label().to_lowercase(), quality.label().to_lowercase()));
        },
        (Some(false), _) => {
          warn(ui, "The film on screen is out of date: clips or lip syncs have been made since it was cut. Cut it again.");
        },
        (None, _) => {
          warn(ui, "The film on screen was cut before Gesso kept track of what went into it. Cut it again to be sure it uses this pass.");
        },
      }
    }
    field(ui, "Finish");
    if let Some(i) = segmented(ui, &Grade::ALL.map(Grade::label), Grade::ALL.iter().position(|g| *g == page.project.grade).unwrap_or(0)) {
      page.project.grade = Grade::ALL[i];
      changed = true;
    }
    ui.label(small("Applied to every shot when the film is cut, so clips from different generations sit together."));
    field(ui, "Fade in from black");
    if let Some(i) = segmented(ui, &FADE_LABELS, FADE_SECONDS.iter().position(|secs| (*secs - page.project.fades.fade_in).abs() < 0.01).unwrap_or(0)) {
      page.project.fades.fade_in = FADE_SECONDS[i];
      changed = true;
    }
    field(ui, "Fade out to black");
    if let Some(i) = segmented(ui, &FADE_LABELS, FADE_SECONDS.iter().position(|secs| (*secs - page.project.fades.fade_out).abs() < 0.01).unwrap_or(0)) {
      page.project.fades.fade_out = FADE_SECONDS[i];
      changed = true;
    }
    if page.project.fades.fade_in > 0.0 || page.project.fades.fade_out > 0.0 {
      changed |= ui.checkbox(&mut page.project.fades.audio, "Fade the sound with the picture").on_hover_text("Off leaves the song exactly as it is, which suits a track with its own intro and ending").changed();
    }
    field(ui, "Format");
    if let Some(i) = segmented(ui, &Format::ALL.map(Format::label), Format::ALL.iter().position(|f| *f == page.project.format).unwrap_or(0)) {
      page.project.format = Format::ALL[i];
      changed = true;
    }
    // Veo films wide or tall only, so the other shapes are the middle of what was filmed.
    let (format, aspect) = (page.project.format, page.project.aspect);
    let kept = format.kept(aspect);
    let (width, height) = format.size(aspect, page.resolution());
    match format {
      Format::AsFilmed => {
        ui.label(small(&format!("{width}\u{d7}{height}, the shape the scenes were filmed in. The Instagram shapes are cut from the middle of it.")));
      },
      _ if kept > 0.999 => {
        ui.label(small(&format!("{width}\u{d7}{height}. Nothing is cropped: the scenes were filmed in this shape.")));
      },
      _ if kept < 0.6 => {
        ui.label(egui::RichText::new(format!("{width}\u{d7}{height}, keeping only the middle {:.0}% of each scene, because this video was filmed {}. For Instagram, set the frame to 9:16 tall on the Visual Style stage before drawing the stills.", kept * 100.0, if aspect == Aspect::Wide { "wide" } else { "tall" })).size(12.0).color(theme::BADGE_BETA));
      },
      _ => {
        ui.label(small(&format!("{width}\u{d7}{height}, keeping the middle {:.0}% of each scene: the {} are cropped, so keep faces away from the edges.", kept * 100.0, if aspect == Aspect::Tall { "top and bottom" } else { "sides" })));
      },
    }
    field(ui, "Resolution");
    if let Some(i) = segmented(ui, &RESOLUTIONS, page.resolution[pass]) {
      page.resolution[pass] = i;
    }
    if format != Format::AsFilmed && page.resolution() != "1080p" {
      ui.label(small("Instagram shows posts 1080 wide. 1080p here gives the sharpest upload; clips filmed at 720p are enlarged to fit."));
    }
    if blank > 0 {
      ui.add_space(6.0);
      ui.label(egui::RichText::new(format!("{blank} scene{} no still or clip yet. Draw {} on the Scenes stage first.", if blank == 1 { " has" } else { "s have" }, if blank == 1 { "it" } else { "them" })).size(12.0).color(theme::BAD));
    } else if stills_held > 0 {
      ui.add_space(6.0);
      ui.label(small(&format!("{stills_held} scene{} without a clip will hold on {} still.", plural(stills_held), if stills_held == 1 { "its" } else { "their" })));
    }
    if page.project.lip_sync && unsynced > 0 {
      ui.add_space(6.0);
      ui.label(small(&format!("{unsynced} sung scene{} not lip-synced yet, so the mouth won't match there.", if unsynced == 1 { " is" } else { "s are" })));
    }
    error_line(ui, page.error.as_deref());
    if run_button(ui, Icon::Film, if page.project.cut.is_some() { "Cut it again" } else { "Cut the film" }, Some("Free".to_owned()), blank == 0 && page.project.cut_shots(quality).is_some() && !busy, line.as_deref().filter(|line| !line.contains("Instagram"))) {
      actions.push(Action::Cut);
    }
    if let Some(cut) = &page.project.cut {
      ui.add_space(10.0);
      if secondary(ui, Icon::Folder, "Show the file", true) {
        actions.push(Action::Reveal(cut.clone()));
      }
    }
    if let Some(cut) = &page.project.cut {
      field(ui, "Instagram copy");
      let share = page.project.share.as_ref().filter(|share| share.path.exists());
      let current = share.is_some_and(|share| &share.of == cut);
      if run_button(ui, Icon::Upload, if current { "Export it again" } else { "Export for Instagram" }, Some("Free".to_owned()), !busy, line.as_deref().filter(|line| line.contains("Instagram"))) {
        actions.push(Action::Share);
      }
      match share {
        Some(share) => {
          let megabytes = share.bytes as f64 / 1_048_576.0;
          ui.label(small(&format!("{megabytes:.0} MB at {:.1} Mbps{}", f64::from(share.kbps) / 1000.0, if current { "." } else { ", made from an earlier cut: export it again." })));
          if secondary(ui, Icon::Folder, "Show the Instagram file", true) {
            actions.push(Action::Reveal(share.path.clone()));
          }
        },
        None => {
          ui.label(small(&format!("A smaller copy of the film for uploading from your phone: H.264 encoded in two passes at a variable {} Mbps (peaks to {:.1}), AAC sound, 1080 pixels across at most. A film already below that rate is brought down to half its own. Encoding takes a few minutes.", cut::SHARE_KBPS / 1000, f64::from(cut::SHARE_PEAK_KBPS) / 1000.0)));
        },
      }
      if format == Format::AsFilmed && page.project.aspect == Aspect::Wide {
        ui.label(small("This film is wide, which Instagram shows small. Choose Reel or Feed under Format and cut it again for a tall one."));
      }
    }
    // The film as its parts, for changes the stages here don't make: reordering, dropping a
    // scene, swapping in a clip made elsewhere.
    ui.add_space(10.0);
    if secondary(ui, Icon::Film, "Open in Edit Video", can_edit && !busy) {
      actions.push(Action::EditFilm);
    }
    ui.label(small("Opens the film as its scenes over the song, not as one flat video. There you can reorder, remove or replace scenes and cut it again."));
  });
  if changed {
    page.touch(ui);
  }
}

// --- Shared pieces ---------------------------------------------------------------------------

/// The scenes as a grid of cards: the still (or a placeholder), the scene's number, time and
/// section, and its beat. With `clips`, badges say whether the clip has been made and, for sung
/// scenes, whether it's been lip-synced. In the final pass, a scene still on its draft still is
/// tagged so.
fn scene_grid(page: &mut MusicVideoPage, ui: &mut Ui, cache: &mut MediaCache, requests: &mut Vec<AppRequest>, clips: bool) {
  let quality = page.quality();
  let (columns, width) = grid_columns(ui.available_width(), CARD_MIN_WIDTH);
  let picture = match page.project.aspect {
    Aspect::Wide => vec2(width, width * 9.0 / 16.0),
    Aspect::Tall => vec2(width, width * 1.2),
  };
  let mut picked = None;
  for row in 0..page.project.shots.len().div_ceil(columns) {
    ui.horizontal_top(|ui| {
      ui.spacing_mut().item_spacing.x = CARD_GAP;
      for index in row * columns..((row + 1) * columns).min(page.project.shots.len()) {
        let shot = &page.project.shots[index];
        let take = shot.take(quality);
        let (rect, resp) = ui.allocate_exact_size(picture + vec2(0.0, CARD_TEXT_HEIGHT + CARD_LYRIC_HEIGHT), Sense::click());
        if !ui.is_rect_visible(rect) {
          continue;
        }
        let image = Rect::from_min_size(rect.min, picture);
        thumbnail(ui, image, cache, shot.still_for(quality).map(PathBuf::as_path), Icon::Image);
        // A scene with an ending frame shows it small in the corner: where the shot lands.
        if shot.wants_ending() {
          let size = vec2(image.width() * 0.34, image.height() * 0.34);
          let inset = Rect::from_min_size(image.right_bottom() - size - vec2(6.0, 6.0), size);
          ui.painter().rect_filled(inset.expand(1.0), theme::RADIUS, Color32::from_black_alpha(200));
          thumbnail(ui, inset, cache, take.end_still.as_deref().or(shot.draft.end_still.as_deref()), Icon::Image);
          let stale = take.end_still.is_some() && shot.end_stale(quality);
          ui.painter().rect_stroke(inset, theme::RADIUS, egui::Stroke::new(1.0, if stale || take.end_still.is_none() { theme::BADGE_BETA } else { theme::LINE_STRONG }), egui::StrokeKind::Inside);
          ui.painter().text(inset.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, "END", FontId::new(9.0, theme::mono()), Color32::WHITE);
        }
        // Where the ending frame's inset is, for the pointer: it has its own hover text and
        // double click.
        let inset_at = |at: egui::Pos2| {
          let size = vec2(image.width() * 0.34, image.height() * 0.34);
          shot.wants_ending() && Rect::from_min_size(image.right_bottom() - size - vec2(6.0, 6.0), size).contains(at)
        };
        let selected = page.selected == Some(index) || (!clips && page.picked.contains(&index));
        if selected || resp.hovered() {
          ui.painter().rect_stroke(image, theme::RADIUS, egui::Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { theme::ACCENT } else { theme::LINE_STRONG }), egui::StrokeKind::Inside);
        }
        if quality == Quality::Final && take.still.is_none() && shot.draft.still.is_some() {
          tag(ui, image, "Draft");
        } else if clips && shot.clip_stale(quality) {
          // The still has been redrawn since this clip was filmed.
          tag(ui, image, "Clip out of date");
        } else if !clips && quality == Quality::Final && shot.still_stale() {
          tag(ui, image, "Out of date");
        }
        // The storyboard shows what went wrong with a still; the Shots stage, with a clip.
        if let Some(error) = if clips { &shot.clip_error } else { &shot.error } {
          failed_badge(ui, image, error);
        } else if clips && take.clip.is_some() {
          badge(ui, image, 0, Icon::Play, theme::ACCENT);
        }
        if !clips && page.picked.contains(&index) {
          badge(ui, image, 2, Icon::Check, theme::ACCENT);
        }
        if shot.sing {
          // Filled once the clip is lip-synced.
          badge(ui, image, 1, Icon::Mic, if take.synced.is_some() && !shot.sync_stale(quality) { theme::ACCENT } else { Color32::from_black_alpha(170) });
        }
        let text = Rect::from_min_max(pos2(rect.left(), image.bottom() + 6.0), pos2(rect.right(), rect.bottom() - CARD_LYRIC_HEIGHT));
        let lyric = Rect::from_min_max(pos2(rect.left(), text.bottom()), rect.max);
        if !shot.slot.lyric.trim().is_empty() {
          // One line, cut short; brighter on the scenes the performer sings on camera.
          let words = shot.slot.lyric.split_whitespace().collect::<Vec<_>>().join(" ");
          let colour = if shot.sing { theme::ACCENT_400 } else { theme::MUTED };
          let galley = ui.painter().layout_no_wrap(format!("\u{201c}{words}\u{201d}"), FontId::new(12.0, egui::FontFamily::Proportional), colour);
          ui.painter().with_clip_rect(lyric).galley(lyric.left_top() + vec2(0.0, 2.0), galley, colour);
        }
        // A flowing scene says so: it is the same take as the one before it.
        let caption = format!("{} \u{b7} {} \u{b7} {:.1}s{}", index + 1, format_time(shot.slot.start as f32), shot.slot.seconds(), if page.project.flows_from(index) { " \u{b7} flows on" } else { "" });
        ui.painter().text(text.left_top(), Align2::LEFT_TOP, caption, FontId::new(11.0, theme::mono()), theme::MUTED);
        ui.painter().text(text.right_top(), Align2::RIGHT_TOP, &shot.slot.section, FontId::new(11.0, theme::mono()), theme::FAINT);
        let line = if shot.beat.is_empty() { &shot.image } else { &shot.beat };
        let galley = ui.painter().layout(line.clone(), FontId::new(12.5, egui::FontFamily::Proportional), theme::INK, text.width());
        ui.painter().with_clip_rect(text).galley(text.left_top() + vec2(0.0, 16.0), galley, theme::INK);
        let hover = if resp.hover_pos().is_some_and(inset_at) {
          format!("Ending frame: {}\n\nDouble-click to see it full size.", shot.ending.trim())
        } else if shot.slot.lyric.trim().is_empty() {
          shot.image.clone()
        } else {
          format!("{}\n\nSung: {}", shot.image, shot.slot.lyric.trim())
        };
        let resp = resp.on_hover_text(hover).on_hover_cursor(egui::CursorIcon::PointingHand);
        // A double click shows the still at full size; on the ending frame's inset, the ending.
        if resp.double_clicked() {
          let on_inset = resp.interact_pointer_pos().is_some_and(inset_at);
          let ending = take.end_still.as_deref().or(shot.draft.end_still.as_deref());
          if let Some(picture) = if on_inset { ending } else { shot.still_for(quality).map(PathBuf::as_path) } {
            requests.push(AppRequest::Preview(file_url(picture)));
          }
        }
        if resp.clicked() {
          picked = Some(index);
        }
      }
    });
    ui.add_space(CARD_GAP);
  }
  let Some(index) = picked else {
    return;
  };
  // On the storyboard, Cmd- or Ctrl-click adds or removes a scene from the selection and
  // Shift-click takes every scene from the last one clicked; a plain click starts over.
  let modifiers = ui.input(|i| i.modifiers);
  if !clips && (modifiers.command || modifiers.ctrl || modifiers.shift) {
    if let Some(first) = page.selected.filter(|_| page.picked.is_empty()) {
      page.picked.insert(first);
    }
    if modifiers.shift {
      let from = page.selected.unwrap_or(index);
      page.picked.extend(from.min(index)..=from.max(index));
    } else if !page.picked.remove(&index) {
      page.picked.insert(index);
    }
  } else {
    page.picked.clear();
  }
  if page.selected != Some(index) {
    page.player = None;
  }
  page.selected = Some(index);
}

/// Plays the file at `path` in `rect`, keeping one player for the page.
fn play(page: &mut MusicVideoPage, ui: &mut Ui, rect: Rect, path: &Path) {
  let url = file_url(path);
  if page.player.as_ref().is_none_or(|player| player.url() != url) {
    page.player = Some(VideoPlayer::new(&url));
  }
  if let Some(player) = &mut page.player {
    player.ui(ui, rect, None);
  }
}

/// A picture's small copy fitted into `rect`, or a placeholder icon while there's none.
fn thumbnail(ui: &mut Ui, rect: Rect, cache: &mut MediaCache, picture: Option<&Path>, placeholder: Icon) {
  ui.painter().rect(rect, theme::RADIUS, theme::SUNKEN, theme::hairline(), egui::StrokeKind::Inside);
  let Some(path) = picture else {
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(22.0, 22.0)), placeholder, theme::FAINT);
    return;
  };
  let small = thumb_path(path);
  let url = file_url(if small.exists() { &small } else { path });
  match cache.get(ui.ctx(), &url) {
    Lookup::Ready(texture) => {
      let size = fit_inside(texture.size_vec2(), rect.shrink(1.0).size());
      egui::Image::new(&texture).paint_at(ui, Rect::from_center_size(rect.center(), size));
    },
    Lookup::Loading => icons::paint_spinner(ui, Rect::from_center_size(rect.center(), vec2(20.0, 20.0)), theme::MUTED),
    Lookup::Failed => icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(22.0, 22.0)), Icon::AlertCircle, theme::BAD),
  }
}

/// A round badge at the picture's top-right corner; `slot` 1 sits to the left of slot 0.
fn badge(ui: &Ui, picture: Rect, slot: usize, icon: Icon, fill: Color32) {
  let dot = Rect::from_center_size(picture.right_top() + vec2(-16.0 - 26.0 * slot as f32, 16.0), vec2(22.0, 22.0));
  ui.painter().circle_filled(dot.center(), 11.0, fill);
  icons::paint(ui.painter(), dot.shrink(6.0), icon, Color32::WHITE);
}

/// A small label at the picture's top-left corner.
fn tag(ui: &Ui, picture: Rect, text: &str) {
  let galley = widgets::caps(ui, text, 9.5, theme::mono_bold(), 1.0, Color32::WHITE);
  let chip = Rect::from_min_size(picture.left_top() + vec2(8.0, 8.0), galley.size() + vec2(10.0, 6.0));
  ui.painter().rect_filled(chip, theme::RADIUS, Color32::from_black_alpha(170));
  ui.painter().galley(chip.min + vec2(5.0, 3.0), galley, Color32::WHITE);
}

fn failed_badge(ui: &mut Ui, picture: Rect, error: &str) {
  badge(ui, picture, 0, Icon::AlertCircle, theme::DANGER);
  let dot = Rect::from_center_size(picture.right_top() + vec2(-16.0, 16.0), vec2(22.0, 22.0));
  ui.interact(dot, ui.id().with(("mv-failed", picture.min.x as i32, picture.min.y as i32)), Sense::hover()).on_hover_text(error);
}

/// How many cards fit across `available`, and how wide each is.
fn grid_columns(available: f32, min_width: f32) -> (usize, f32) {
  let columns = (((available + CARD_GAP) / (min_width + CARD_GAP)).floor() as usize).max(1);
  (columns, (available - CARD_GAP * (columns - 1) as f32) / columns as f32)
}

/// The middle column, scrolling, at a comfortable reading width.
fn column(ui: &mut Ui, rect: Rect, id: &str, body_ui: impl FnOnce(&mut Ui)) {
  scroll(ui, rect, id, TEXT_COLUMN, body_ui);
}

/// The middle column at full width, for grids.
fn column_wide(ui: &mut Ui, rect: Rect, id: &str, body_ui: impl FnOnce(&mut Ui)) {
  scroll(ui, rect, id, f32::INFINITY, body_ui);
}

fn scroll(ui: &mut Ui, rect: Rect, id: &str, max_width: f32, body_ui: impl FnOnce(&mut Ui)) {
  let inner = rect.shrink2(vec2(24.0, 20.0));
  let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
  egui::ScrollArea::vertical().id_salt(("mv-stage", id)).auto_shrink([false, false]).show(&mut child, |ui| {
    ui.set_width((inner.width() - 12.0).min(max_width));
    body_ui(ui);
    ui.add_space(12.0);
  });
}

/// A stage's number, title and one-line explanation.
fn heading(ui: &mut Ui, stage: Stage, title: &str, blurb: &str) {
  widgets::hud(ui, &format!("{:02} / {}", stage.number(), stage.label()), theme::FAINT);
  ui.add_space(6.0);
  ui.label(widgets::heading(title, 30.0));
  ui.add_space(4.0);
  ui.label(egui::RichText::new(blurb).size(13.5).color(theme::MUTED));
  ui.add_space(16.0);
}

/// A bordered block with a small label over its content.
/// A card with a link in its header to work on its contents with the writer; returns whether the
/// link was clicked.
fn workable_card(ui: &mut Ui, title: String, content: impl FnOnce(&mut Ui)) -> bool {
  let mut asked = false;
  egui::Frame::new().fill(theme::WASH).stroke(theme::hairline()).corner_radius(theme::RADIUS).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
    ui.set_width(ui.available_width());
    ui.horizontal(|ui| {
      widgets::hud(ui, &title, theme::FAINT);
      ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        asked = ui.add(egui::Button::new(egui::RichText::new("Work on this with AI").size(12.0).color(theme::MUTED)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Talk this section through with the writer, then put the result back here").clicked();
      });
    });
    ui.add_space(6.0);
    content(ui);
  });
  ui.add_space(CARD_GAP);
  asked
}

fn card(ui: &mut Ui, title: String, content: impl FnOnce(&mut Ui)) {
  egui::Frame::new().fill(theme::WASH).stroke(theme::hairline()).corner_radius(theme::RADIUS).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
    ui.set_width(ui.available_width());
    widgets::hud(ui, &title, theme::FAINT);
    ui.add_space(6.0);
    content(ui);
  });
  ui.add_space(CARD_GAP);
}

/// A card whose text is edited in place or worked on with the writer; returns whether it changed.
fn edit_card(ui: &mut Ui, title: &str, text: &mut String, rows: usize, target: Target, actions: &mut Vec<Action>) -> bool {
  let mut changed = false;
  if workable_card(ui, title.to_owned(), |ui| changed = edit_text(ui, title, text, rows)) {
    actions.push(Action::Workshop(target));
  }
  changed
}

/// Body text edited in place, with no box of its own; returns whether it changed.
fn edit_text(ui: &mut Ui, id: &str, text: &mut String, rows: usize) -> bool {
  ui.add(egui::TextEdit::multiline(text).id_salt(id).frame(egui::Frame::NONE).desired_rows(rows).desired_width(f32::INFINITY).font(body_font()).text_color(theme::INK).hint_text(egui::RichText::new("Click to write\u{2026}").color(theme::FAINT))).changed()
}

/// One line edited in place in `font`; returns whether it changed.
fn edit_line(ui: &mut Ui, id: &str, text: &mut String, hint: &str, font: FontId, width: f32) -> bool {
  ui.add(egui::TextEdit::singleline(text).id_salt(id).frame(egui::Frame::NONE).desired_width(width).font(font).text_color(theme::INK).hint_text(egui::RichText::new(hint).color(theme::FAINT))).changed()
}

/// A heading edited in place, wrapping onto as many lines as it needs.
fn edit_heading(ui: &mut Ui, id: &str, text: &mut String, hint: &str, size: f32) -> bool {
  ui.add(egui::TextEdit::multiline(text).id_salt(id).frame(egui::Frame::NONE).desired_rows(1).desired_width(f32::INFINITY).font(FontId::new(size, theme::display())).text_color(theme::INK).hint_text(egui::RichText::new(hint).color(theme::FAINT))).changed()
}

fn body_font() -> FontId {
  FontId::new(13.5, egui::FontFamily::Proportional)
}

/// The splash a stage shows before it has anything.
fn empty(ui: &mut Ui, icon: Icon, title: &str, text: &str) {
  let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::hover());
  ui.painter().rect(rect, theme::RADIUS, theme::fade(theme::INK, 0.015), egui::Stroke::new(1.0, theme::LINE_DASHED), egui::StrokeKind::Inside);
  widgets::corner_marks(ui.painter(), rect);
  icons::paint(ui.painter(), Rect::from_center_size(rect.center() - vec2(0.0, 40.0), vec2(24.0, 24.0)), icon, theme::MUTED);
  ui.painter().text(rect.center() - vec2(0.0, 4.0), Align2::CENTER_CENTER, title, FontId::new(20.0, theme::display()), theme::INK);
  let galley = ui.painter().layout(text.to_owned(), FontId::new(13.0, egui::FontFamily::Proportional), theme::MUTED, (rect.width() - 80.0).min(460.0));
  ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, rect.center().y + 16.0), galley, theme::MUTED);
}

/// A multi-line editor in a sunken box; returns whether the text changed.
fn text_box(ui: &mut Ui, id: &str, text: &mut String, hint: &str, rows: usize) -> bool {
  let mut changed = false;
  egui::Frame::new().fill(theme::SUNKEN).stroke(theme::hairline()).corner_radius(theme::RADIUS).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
    changed = ui.add(egui::TextEdit::multiline(text).id_salt(id).frame(egui::Frame::NONE).desired_rows(rows).desired_width(f32::INFINITY).font(FontId::new(14.5, egui::FontFamily::Proportional)).hint_text(egui::RichText::new(hint).color(theme::FAINT))).changed();
  });
  changed
}

/// The song's length; returns whether it was changed.
fn length_choice(ui: &mut Ui, length: &mut SongLength) -> bool {
  field(ui, "Song length");
  match segmented(ui, &SongLength::ALL.map(SongLength::label), SongLength::ALL.iter().position(|l| l == length).unwrap_or(3)) {
    Some(i) => {
      *length = SongLength::ALL[i];
      true
    },
    None => false,
  }
}

fn writer_choice(ui: &mut Ui, writer: &mut Writer) {
  field(ui, "Writer");
  if let Some(i) = segmented(ui, &Writer::ALL.map(Writer::label), Writer::ALL.iter().position(|w| w == writer).unwrap_or(0)) {
    *writer = Writer::ALL[i];
  }
}

/// Which image model the current pass draws with.
fn picture_model(ui: &mut Ui, pro: bool) {
  ui.label(small(if pro { "Final pass: Nano Banana Pro, which holds a face and outfit better and renders finer detail, at about twice the price." } else { "Draft pass: Nano Banana 2, fast and cheap. Switch the quality to Final in the left rail once the direction is settled." }));
}

/// A stage's main button with what it costs beside it, and the run's progress line while it's
/// working. Returns `true` when clicked.
/// `text` cut to fit `width` in `font`, with an ellipsis when it had to be cut.
fn fit_text(ui: &Ui, text: &str, font: &FontId, width: f32) -> String {
  let measure = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), font.clone(), theme::INK).size().x);
  if measure(text) <= width {
    return text.to_owned();
  }
  let chars: Vec<char> = text.chars().collect();
  let mut keep = chars.len();
  while keep > 0 {
    keep -= 1;
    let cut: String = chars[..keep].iter().collect::<String>().trim_end().to_owned() + "\u{2026}";
    if measure(&cut) <= width {
      return cut;
    }
  }
  "\u{2026}".to_owned()
}

fn run_button(ui: &mut Ui, icon: Icon, text: &str, cost: Option<String>, enabled: bool, progress: Option<&str>) -> bool {
  ui.add_space(12.0);
  let mut clicked = false;
  // Wrapped, so a long label's cost drops to the next line instead of running off the panel.
  ui.horizontal_wrapped(|ui| {
    let working = progress.is_some();
    clicked = ui.add_enabled_ui(enabled && !working, |ui| widgets::button(ui, Some(icon), if working { "Working\u{2026}" } else { text }, widgets::Kind::Accent, 0.0, theme::CONTROL_H)).inner.clicked();
    if working {
      let (spinner, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
      icons::paint_spinner(ui, spinner, theme::MUTED);
    } else if let Some(cost) = cost {
      ui.add_space(6.0);
      // The price moves to the next line whole, never split at its space.
      ui.add(egui::Label::new(egui::RichText::new(cost).size(12.5).family(theme::mono()).color(theme::MUTED)).wrap_mode(egui::TextWrapMode::Extend)).on_hover_text("Estimated at list prices; billed to your own account");
    }
  });
  if let Some(line) = progress {
    ui.add_space(4.0);
    ui.label(small(line));
  }
  clicked
}

fn secondary(ui: &mut Ui, icon: Icon, text: &str, enabled: bool) -> bool {
  ui.add_enabled_ui(enabled, |ui| widgets::button(ui, Some(icon), text, widgets::Kind::Secondary, 0.0, 30.0)).inner.clicked()
}

fn stop_button(ui: &mut Ui, running: bool, actions: &mut Vec<Action>) {
  if running {
    ui.add_space(8.0);
    if widgets::button(ui, Some(Icon::X), "Stop", widgets::Kind::Secondary, 0.0, 30.0).on_hover_text("Stops before the next one starts; the ones in flight finish and are billed").clicked() {
      actions.push(Action::Stop);
    }
  }
}

fn next_button(ui: &mut Ui, next: Stage, enabled: bool, actions: &mut Vec<Action>) {
  ui.add_space(18.0);
  ui.separator();
  ui.add_space(10.0);
  let clicked = ui.add_enabled_ui(enabled, |ui| widgets::button(ui, Some(Icon::ChevronRight), &format!("Next: {}", next.label()), widgets::Kind::Primary, 0.0, theme::CONTROL_H)).inner.clicked();
  if clicked {
    actions.push(Action::Go(next));
  }
}

fn error_line(ui: &mut Ui, error: Option<&str>) {
  if let Some(error) = error {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(error).size(12.0).color(theme::BAD));
  }
}

fn chip(ui: &mut Ui, text: &str) {
  let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::new(11.5, theme::mono()), theme::MUTED);
  let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(16.0, 8.0), Sense::hover());
  ui.painter().rect(rect, 99.0, theme::WASH, theme::hairline(), egui::StrokeKind::Inside);
  ui.painter().galley(rect.center() - galley.size() / 2.0, galley, theme::MUTED);
}

pub(super) fn label(text: &str) -> egui::RichText {
  egui::RichText::new(text).size(12.0).family(theme::medium()).color(theme::MUTED)
}

pub(super) fn body(text: &str) -> egui::RichText {
  egui::RichText::new(text).size(13.5).color(theme::INK)
}

pub(super) fn small(text: &str) -> egui::RichText {
  egui::RichText::new(text).size(12.0).color(theme::FAINT)
}

fn estimate(cost: f64) -> String {
  format!("\u{2248} {}", usd(cost))
}

fn plural(n: usize) -> &'static str {
  if n == 1 {
    ""
  } else {
    "s"
  }
}

fn energy_colour(energy: Energy) -> Color32 {
  match energy {
    Energy::Low => theme::fade(theme::ACCENT_400, 0.45),
    Energy::Medium => theme::fade(theme::ACCENT_400, 0.75),
    Energy::High => theme::ACCENT_INK,
  }
}

/// A `#rrggbb` swatch as a colour (mid-grey when it isn't one).
fn colour(hex: &str) -> Color32 {
  let digits = hex.trim_start_matches('#');
  match (digits.len(), u32::from_str_radix(digits, 16)) {
    (6, Ok(rgb)) => Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
    _ => Color32::GRAY,
  }
}

/// The date of an RFC 3339 timestamp (`2026-11-05`).
/// A saved time as the day and the minute, in the user's own time.
fn when(timestamp: &str) -> String {
  chrono::DateTime::parse_from_rfc3339(timestamp).map(|at| at.with_timezone(&chrono::Local).format("%-d %b %H:%M").to_string()).unwrap_or_else(|_| day(timestamp).to_owned())
}

fn day(timestamp: &str) -> &str {
  timestamp.get(..10).unwrap_or(timestamp)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn cards_fill_the_width_evenly() {
    let (columns, width) = grid_columns(900.0, 210.0);
    assert_eq!(columns, 4);
    assert!((width * 4.0 + CARD_GAP * 3.0 - 900.0).abs() < 0.01);
    assert_eq!(grid_columns(100.0, 210.0).0, 1);
  }

  #[test]
  fn the_lip_sync_note_says_what_is_still_needed() {
    assert!(lip_sync_note(false, true, true, 3).starts_with("Off"));
    assert!(lip_sync_note(true, false, true, 3).contains("fal API key in Settings"));
    assert!(lip_sync_note(true, true, false, 0).contains("will mark the scenes"));
    assert!(lip_sync_note(true, true, true, 0).contains("No scene is marked"));
    assert_eq!(lip_sync_note(true, true, true, 1), "1 scene marked as sung. Their clips are lip-synced on the Shots stage.");
  }

  #[test]
  fn swatches_and_dates_read_what_theyre_given() {
    assert_eq!(colour("#0a0b0c"), Color32::from_rgb(10, 11, 12));
    assert_eq!(colour("nonsense"), Color32::GRAY);
    assert_eq!(day("2026-11-05T19:04:00+00:00"), "2026-11-05");
    assert_eq!(day("soon"), "soon");
  }
}
