//! What the writer model is asked at each stage (the song, the creative read, the visual style,
//! the creative brief, the scenes), and how its replies are read. The prompts ask for JSON; the
//! readers take whatever JSON is in the reply, so a model that wraps it in prose or a code fence
//! still works.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::plan::{Energy, Section, Slot, SongLength};
use super::sentence;

/// A song on paper: what the music model is given.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
  pub title: String,
  /// The music direction: genre, tempo, instruments, vocal delivery.
  pub style: String,
  /// Lyrics with `[Verse]`-style section tags.
  pub lyrics: String,
}

/// What a listening model makes of the track.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Read {
  /// Two or three words ("frenetic edge").
  pub mood: String,
  pub genre: String,
  /// How the track moves: where it builds, breathes and hits.
  pub summary: String,
}

/// A line of the lyrics and when it's sung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimedLine {
  pub time: f64,
  pub text: String,
}

/// Everything a listener reported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
  pub read: Read,
  pub sections: Vec<Section>,
  pub lines: Vec<TimedLine>,
}

/// A named colour of the palette.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Swatch {
  pub name: String,
  /// `#rrggbb`.
  pub hex: String,
}

/// The look guiding every picture in the video.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
  /// The look in one sentence.
  pub statement: String,
  pub palette: Vec<Swatch>,
  pub lighting: String,
  pub texture: String,
  /// The common style block: the words added to every image and clip prompt.
  pub block: String,
}

/// Someone or something the video shows: the performer, the venue, a prop.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subject {
  pub name: String,
  /// The performer's role, a venue's mood; empty for props.
  pub role: String,
  /// What the camera sees, specific enough for an image model to draw it the same every time.
  pub description: String,
}

/// The creative idea connecting the track, the performer and the visual world.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brief {
  pub title: String,
  pub logline: String,
  /// The arc: what drives the performance from start to finish.
  pub drive: String,
  pub vision: String,
  /// What the cuts lock onto.
  pub editing: String,
  pub motifs: Vec<String>,
  pub character: Subject,
  pub venue: Subject,
  pub props: Vec<Subject>,
  /// The story the film tells, in chapters laid over the song's sections, in order. The scenes
  /// are written to it, so the film goes somewhere instead of repeating one picture.
  pub story: Vec<Chapter>,
}

/// One chapter of the story: a stretch of the song and what happens in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chapter {
  /// Two or three words ("The summons").
  pub name: String,
  /// The sections of the song it covers ("Intro and Verse 1").
  pub span: String,
  /// What the performer does and what changes, in a sentence or two.
  pub happens: String,
}

/// One message in a conversation about a section of the brief or the style.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
  pub from_user: bool,
  pub text: String,
}

/// The writer's answer in that conversation: what it says, and the section's fields after its
/// change (unchanged ones as they were).
#[derive(Clone, Debug, PartialEq)]
pub struct Revision {
  pub reply: String,
  pub fields: Vec<(String, String)>,
}

/// What the image and video prompts carry from the style and the brief.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Design {
  /// The common style block.
  pub look: String,
  pub character: String,
  pub venue: String,
}

/// One scene as the writer describes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlannedShot {
  pub index: usize,
  /// The opening frame, for the image model.
  pub image: String,
  /// What moves, for the video model.
  pub motion: String,
  /// The scene's feeling in a few words ("confrontational and manic").
  pub beat: String,
  /// The performer sings the scene's line to the camera.
  pub sing: bool,
  /// The frame the scene ends on, for the image model.
  pub ending: String,
  /// The writer's suggestion that the scene carry on from the one before without a cut.
  pub flows: bool,
  /// What the scene adds to the story, in a short sentence.
  pub story: String,
}

pub const SONGWRITER: &str = "You are a songwriter and music producer. You write wholly original songs. \
Never quote or closely paraphrase the lyrics of an existing song: when an idea leans on a known song, artist or genre, \
carry over only its general energy, structure and attitude, with entirely new words. \
Describe music by genre, era, tempo, instruments, production and vocal delivery, and never by the name of an artist, band or song, \
because the music model refuses those. Reply with JSON only.";

/// The scout who finds something current to write about.
pub const TREND_SCOUT: &str = "You find subjects for songs in what is happening in the world right now. You search the web before answering, and you only put forward things that are really current.";

/// Asks for one current trend, searched for on the web, turned into an idea for a song.
pub fn trend_prompt(about: &str, today: &str) -> String {
  let scope = if about.trim().is_empty() { "anything: culture, the internet, music, sport, science, politics, the news, a meme, a product, a mood people share".to_owned() } else { format!("this area: {}", about.trim()) };
  format!(
    "Today is {today}. Search the web and find one thing that is trending or in the news this week, in {scope}. \
     Pick the one with the most feeling and the best pictures in it: something a song could be about, with a point of view, not a list of facts. Avoid tragedies and anything that would need a real person's name or face in the video.\n\n\
     Reply with a JSON object and nothing else:\n\
     - \"about\": the trend in one line, as a headline, so the person knows what was found.\n\
     - \"why_now\": two or three sentences on what is actually happening and where it is being talked about (which sites, shows or communities), so the person can see where the idea came from.\n\
     - \"idea\": the song idea in three to five sentences, as a brief to a songwriter: what it is about, the feeling, the point of view, the kind of music it wants, and one or two concrete images from the trend to build on. Mention no real person by name."
  )
}

/// The idea and the headline from the scout's reply.
pub fn parse_trend(reply: &str) -> Option<(String, String, String)> {
  let json = find_json(reply)?;
  let idea = text(&json["idea"]);
  let about = text(&json["about"]);
  (!idea.is_empty()).then(|| (idea, if about.is_empty() { "A current trend".to_owned() } else { about }, text(&json["why_now"])))
}

/// What an ending frame is, for the writer: the scenes prompt and the endings prompt share it.
const ENDING_RULES: &str = "the last frame of the scene in one or two sentences: what the camera sees once the movement has finished. \
Same place, same light and the same performer as the opening frame, changed only by what the movement does in the scene's few seconds: \
where the camera has arrived (name the framing: wide, medium, close-up, detail), where the performer now is and their pose. \
It must be reachable from the opening frame in one continuous shot, with no cut and no change of location. \
When the performer sings the scene, its face or front stays towards the camera with the mouth (or what it sings with) in clear view and nothing in front of it: no microphone, hands, hair or props. Never describe the performer's face, hair, build or clothes.";

pub const DIRECTOR: &str = "You are a music video director. You invent original performers and settings: \
no real people, no existing characters, no brand names. You write for image and video models, so you describe what the camera sees, \
concretely, in plain words. Reply with JSON only.";

pub const EDITOR: &str = "You are a script editor working with a music video director on one section of their creative brief or visual style. \
You change only what you are asked to change and keep the rest of the wording as it is. You invent original performers and settings: \
no real people, no existing characters, no brand names. The text is read by image and video models, so it describes what the camera sees, \
concretely, in plain words. Reply with JSON only.";

pub const LISTENER: &str = "You mark up songs for a music video editor. You listen to the whole track and report its mood, where each section starts and ends, and when each line is sung, in seconds. Reply with JSON only.";

/// Asks for the next reply in a conversation about one section: `turns` ends with what the director
/// just said, and `fields` is the section as it stands (after any earlier changes).
pub fn workshop_prompt(context: &str, section: &str, fields: &[(String, String)], turns: &[Turn]) -> String {
  let current: serde_json::Map<String, Value> = fields.iter().map(|(key, text)| (key.clone(), Value::String(text.clone()))).collect();
  let (latest, earlier) = turns.split_last().map_or(("", turns), |(last, rest)| (last.text.trim(), rest));
  let mut prompt = format!("The film, for context only (don't rewrite it):\n{}\n\nThe section being worked on: {section}\nAs it stands, by field:\n{}\n\n", context.trim(), Value::Object(current));
  if !earlier.is_empty() {
    prompt.push_str("The conversation so far:\n");
    for turn in earlier {
      prompt.push_str(&format!("{}: {}\n", if turn.from_user { "Director" } else { "You" }, turn.text.trim()));
    }
    prompt.push('\n');
  }
  prompt.push_str(&format!(
    "The director now says:\n{latest}\n\n\
     Reply with JSON: {{\"reply\": one or two sentences to the director saying what you changed or answering their question, \
     \"fields\": the same field names, each with its full text after your change}}. \
     Make the smallest change that does what was asked, and return every field you didn't change exactly as given. \
     If the director only asked a question or wants options, answer in \"reply\" and return the fields unchanged.",
  ));
  prompt
}

/// Asks for a song from an idea, or a rewrite of `current` following `notes`.
pub fn song_prompt(idea: &str, notes: &str, current: Option<&Draft>, length: SongLength) -> String {
  let mut prompt = format!("The idea for the song:\n{}\n\n", idea.trim());
  if let Some(draft) = current {
    prompt.push_str(&format!("The current draft, titled \"{}\".\nMusic direction: {}\nLyrics:\n{}\n\n", draft.title.trim(), draft.style.trim(), draft.lyrics.trim()));
  }
  if !notes.trim().is_empty() {
    prompt.push_str(&format!("Notes from the artist, which take priority:\n{}\n\n", notes.trim()));
  }
  prompt.push_str(if current.is_some() { "Rewrite the song following the notes. Keep what they don't mention.\n\n" } else { "Write the song.\n\n" });
  prompt.push_str(
    "Reply with a JSON object with these keys:\n\
     - \"title\": a short title.\n\
     - \"style\": the music direction in two or three sentences: genre and era, tempo in BPM, instruments and production, and how the vocal is delivered. No artist, band or song names.\n\
     - \"lyrics\": the full lyrics, each section headed by a tag on its own line such as [Intro], [Verse 1], [Chorus], [Bridge], [Break] or [Outro]. \
     Instrumental sections are a tag with no lines under it. ",
  );
  prompt.push_str(length.writing_line());
  prompt
}

/// Asks what the track is like, where its sections fall and when its lines are sung. Goes with
/// the audio itself.
pub fn listen_prompt(lyrics: &str, duration: f64) -> String {
  let lyrics = if lyrics.trim().is_empty() { "(none supplied)".to_owned() } else { lyrics.trim().to_owned() };
  format!(
    "The attached track is {duration:.1} seconds long. Its lyrics as written (the recording may differ):\n{lyrics}\n\n\
     Listen to the whole track and reply with a JSON object with these keys:\n\
     - \"mood\": the track's mood in two or three words.\n\
     - \"genre\": its genre and close relatives, comma-separated.\n\
     - \"summary\": three or four sentences on how the track moves: how it opens, where the energy builds and peaks, the vocal delivery, how it ends.\n\
     - \"sections\": an array, in order, covering the track from 0 to {duration:.1} seconds with no gaps. Each item has \"name\" (Intro, Verse 1, Chorus, Bridge, Break, Outro and so on), \
     \"start\" and \"end\" in seconds, \"energy\" (\"low\", \"medium\" or \"high\"), and \"lyrics\" (the lines actually sung in that section, one per line; empty when it's instrumental).\n\
     - \"lines\": an array with one item per sung line, in order, each with \"time\" (when the line starts, in seconds) and \"text\"."
  )
}

/// Asks for the visual style. `direction` is the user's own note on the look, when they gave one.
pub fn style_prompt(idea: &str, draft: &Draft, read: &Read, direction: &str) -> String {
  let mut prompt = song_context(idea, draft, read);
  if !direction.trim().is_empty() {
    prompt.push_str(&format!("The artist's direction for the look, which takes priority:\n{}\n\n", direction.trim()));
  }
  prompt.push_str(
    "Design the visual style of the music video. Reply with a JSON object with these keys:\n\
     - \"statement\": the look in one sentence, tied to how the track sounds.\n\
     - \"palette\": four colours, each an object with \"name\" and \"hex\" (#rrggbb).\n\
     - \"lighting\": one sentence.\n\
     - \"texture\": one sentence on film stock, grain and print texture.\n\
     - \"block\": the common style block, one or two sentences of plain description (film stock, grain, contrast, lens, lighting) that will be added to every image and video prompt so all shots match. \
     No story and no subject in it, only how the picture looks.",
  );
  prompt
}

/// What a story is: chapters laid over the song, each leaving the performer somewhere new.
const STORY_RULES: &str = "the story the film tells, as an array of four or five chapters in order, covering the whole song. Each chapter is an object with \
\"name\" (two or three words), \"span\" (the sections of the song it covers, by their tags, such as \"Intro and Verse 1\"; together the chapters cover every section in order, and a repeated chorus belongs to a later chapter each time it returns) \
and \"happens\" (one or two sentences: what the performer does there and what changes). Shape it as a story: a situation at the start, something that complicates it, a turn, a peak, and an ending that answers the opening. \
Each chapter leaves the performer somewhere different from where it found them: a new place in the venue, a new activity, or a changed situation. Draw on what the lyrics say, and tell it through action and place, never with words on screen.";

/// Asks for the creative brief: the idea, the performer, the venue and the props.
pub fn brief_prompt(idea: &str, draft: &Draft, read: &Read, style: &Style) -> String {
  format!(
    "{}The visual style: {} {}\n\n\
     Write the creative brief for the music video. Reply with a JSON object with these keys:\n\
     - \"title\": a short working title for the film.\n\
     - \"logline\": one sentence: who does what, where, and how it looks.\n\
     - \"drive\": the arc of the performance in one or two sentences, from how it starts to where it peaks.\n\
     - \"vision\": the director's vision in two or three sentences.\n\
     - \"editing\": what the cuts lock onto (drum hits, vocal consonants, bar lines) and how held shots and fast cuts alternate, in one or two sentences.\n\
     - \"motifs\": three recurring visual motifs, each a short phrase.\n\
     - \"character\": the performer, an object with \"name\", \"role\" and \"description\". The performer is whatever the idea calls for: a person, a creature, a robot, a machine, an animal, an object, a band of them. \
     When the idea or the lyrics name or describe the performer (a robot on tracks with many arms, say), the performer is exactly that, not a person standing in for it. The description is two or three sentences on an original performer: its shape and build, its face or front, its surface (skin and hair, or metal, fur, paint), what it wears or carries, and how it moves, \
     specific enough that an image model draws the same performer every time.\n\
     - \"venue\": the main location, an object with \"name\", \"role\" (its mood in a few words) and \"description\" (two sentences on what the camera sees there).\n\
     - \"props\": one to three signature props or costume details, each an object with \"name\" and \"description\".\n\
     - \"story\": {STORY_RULES}",
    song_context(idea, draft, read),
    style.statement.trim(),
    style.block.trim()
  )
}

/// What the writer is told about singing when clips can't be lip-synced.
const NO_SINGING: &str = "The clips are silent and can't lip-sync, so avoid close-ups of the performer singing; prefer movement, gesture, glances at the lens and cutaways.";
/// What it's told when they can: which scenes to sing, and how to frame them so the sync holds.
const SINGING: &str = "Some scenes are lip-synced to the vocal afterwards. Mark a scene \"sing\": true when the performer should sing its line to the camera: about a third to a half of the scenes that have something sung over them, favouring choruses and the lines that matter most, and never a scene with nothing sung. Frame a sung scene as a close-up or medium close-up with the performer's face towards the lens, the mouth clearly visible, well lit and never covered, and keep the head fairly steady: the sync breaks when the face turns away or moves fast. In a sung scene's \"image\", \"motion\" and \"ending\", nothing is in front of the mouth or passes in front of it: no microphone of any kind (the performer holds none and no mic or stand is before the face), no hands, hair, drink, smoke or prop, and no one crossing between the camera and the performer. Put microphones and props in unsung scenes, or out of frame. Every other scene is \"sing\": false and shows movement, gesture and cutaways, with no one mouthing words.";

/// How the scenes serve the story, so the film goes somewhere rather than showing one picture
/// from different angles.
const SCENE_STORY_RULES: &str = "Tell the story in order, scene by scene: each scene falls in the chapter whose span covers its section, and the scenes of a chapter carry out what happens in it, so that by the last scene the whole story has been told and its ending reached. \
Every scene shows something new: a different action, a different part of the venue, a prop or motif introduced, used or paid off, or a change in the performer's situation. Never show the action of the scene before again from another angle, and never return to an earlier scene's picture unless the story calls back to it on purpose. \
When a chorus comes round again, the music repeats but the picture has moved on: the performer is further along the story than the last time it played. The last scenes resolve what the first ones set up.";

/// Asks for a picture and a movement for each slot. With `lip_sync`, the writer also marks the
/// scenes the performer sings to the camera.
pub fn scenes_prompt(brief: &Brief, style: &Style, slots: &[Slot], lip_sync: bool) -> String {
  let mut list = String::new();
  for slot in slots {
    list.push_str(&format!("{}. {} \u{b7} {:.1}s long \u{b7} energy {}", slot.index, slot.section, slot.seconds(), energy_word(slot.energy)));
    if !slot.lyric.is_empty() {
      list.push_str(&format!(" \u{b7} sung: {}", slot.lyric));
    }
    list.push('\n');
  }
  let props: Vec<String> = brief.props.iter().map(|p| format!("{} ({})", p.name.trim(), p.description.trim())).collect();
  format!(
    "The film is \"{}\". {}\nThe arc: {}\nThe director's vision: {}\nEditing: {}\nRecurring motifs: {}\n\
     The performer, {}: {}\nThe venue, {}: {}\nProps: {}\nThe look: {}\n{}\n\
     The video is cut into {} scenes, listed below with the section each falls in, how long it runs and what is sung over it:\n{list}\n\
     Write every scene. Reply with a JSON object with one key, \"scenes\": an array with one item per scene, in order. Each item has:\n\
     - \"index\": the scene's number from the list.\n\
     - \"story\": what this scene adds to the story in one short sentence: the new thing it shows that no earlier scene has.\n\
     - \"image\": the opening frame in one or two sentences: who or what is in it, the framing (wide, medium, close-up, detail), where in the venue, and the light. Don't restate the overall look; it is added to every scene. Call the performer \"the performer\" and say what they are doing and where; never describe their face, hair, build or clothes, which come from their reference picture.\n\
     - \"motion\": what happens over the scene in one sentence: the performer's movement and the camera's.\n\
     - \"ending\": {ENDING_RULES}\n\
     - \"flows\": true when the scene carries on from the scene before it without a cut, as one continuous take: its opening frame is then exactly that scene's ending frame, so write its \"image\" as that same frame, in the same place and moment. \
     Use it to build longer passages of two to four scenes where the music holds one feeling or one movement carries through, such as a verse, a build or a walk through the venue; about a third of the scenes, never the first one. \
     false for a cut: at a change of section, place or time, on a hit, and wherever the film needs a new angle.\n\
     - \"beat\": the scene's feeling in two to four words.{}\n\n\
     {SCENE_STORY_RULES} Vary the framing from scene to scene, keep the performer in most of them, and bring the motifs and props back. \
     Match the energy: low is stillness and slow moves, high is fast, abrupt movement. \
     Illustrate what is sung where it helps, without showing words on screen. {}",
    brief.title.trim(),
    brief.logline.trim(),
    brief.drive.trim(),
    brief.vision.trim(),
    brief.editing.trim(),
    brief.motifs.join("; "),
    brief.character.name.trim(),
    brief.character.description.trim(),
    brief.venue.name.trim(),
    brief.venue.description.trim(),
    if props.is_empty() { "none".to_owned() } else { props.join("; ") },
    style.block.trim(),
    story_lines(brief),
    slots.len(),
    if lip_sync { "\n- \"sing\": true or false, as described below." } else { "" },
    if lip_sync { SINGING } else { NO_SINGING }
  )
}

pub fn parse_draft(reply: &str) -> anyhow::Result<Draft> {
  let json = find_json(reply).ok_or_else(|| anyhow::anyhow!("The writer didn't reply with a song"))?;
  let lyrics = lines_text(&json["lyrics"]);
  anyhow::ensure!(!lyrics.trim().is_empty(), "The writer's reply had no lyrics");
  Ok(Draft { title: text(&json["title"]), style: text(&json["style"]), lyrics })
}

/// What a listener reported; sections and lines are empty when the reply has none worth using.
pub fn parse_heard(reply: &str) -> Heard {
  let Some(json) = find_json(reply) else {
    return Heard::default();
  };
  let read = Read { mood: text(&json["mood"]), genre: text(&json["genre"]), summary: text(&json["summary"]) };
  let sections = array(&json, "sections")
    .iter()
    .filter_map(|item| {
      let (start, end) = (seconds(&item["start"])?, seconds(&item["end"])?);
      let name = text(&item["name"]);
      let energy = item["energy"].as_str().map_or_else(|| Energy::of_section(&name), Energy::parse);
      (end > start).then(|| Section { name: if name.is_empty() { "Section".to_owned() } else { name }, start, end, energy, lyrics: lines_text(&item["lyrics"]) })
    })
    .collect();
  let lines = json.get("lines").and_then(Value::as_array).into_iter().flatten().filter_map(|item| Some(TimedLine { time: seconds(&item["time"])?, text: text(&item["text"]) })).filter(|line| !line.text.is_empty()).collect();
  Heard { read, sections, lines }
}

pub fn parse_style(reply: &str) -> anyhow::Result<Style> {
  let json = find_json(reply).ok_or_else(|| anyhow::anyhow!("The writer didn't reply with a visual style"))?;
  let palette = json.get("palette").and_then(Value::as_array).into_iter().flatten().filter_map(|item| Some(Swatch { name: text(&item["name"]), hex: hex(&item["hex"])? })).collect();
  let style = Style { statement: text(&json["statement"]), palette, lighting: text(&json["lighting"]), texture: text(&json["texture"]), block: text(&json["block"]) };
  anyhow::ensure!(!style.block.is_empty() || !style.statement.is_empty(), "The writer's reply had no visual style");
  Ok(style)
}

pub fn parse_brief(reply: &str) -> anyhow::Result<Brief> {
  let json = find_json(reply).ok_or_else(|| anyhow::anyhow!("The writer didn't reply with a brief"))?;
  let subject = |value: &Value| Subject { name: text(&value["name"]), role: text(&value["role"]), description: text(&value["description"]) };
  let brief = Brief { title: text(&json["title"]), logline: text(&json["logline"]), drive: text(&json["drive"]), vision: text(&json["vision"]), editing: text(&json["editing"]), motifs: json.get("motifs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(|m| m.trim().to_owned()).filter(|m| !m.is_empty()).collect(), character: subject(&json["character"]), venue: subject(&json["venue"]), props: json.get("props").and_then(Value::as_array).into_iter().flatten().map(subject).filter(|p| !p.name.is_empty() || !p.description.is_empty()).collect(), story: parse_story(&json["story"]) };
  anyhow::ensure!(!brief.character.description.is_empty(), "The writer's brief had no performer");
  Ok(brief)
}

/// The scenes a writer described, by index. Slots it skipped are left for the caller to fill.
pub fn parse_scenes(reply: &str) -> Vec<PlannedShot> {
  let Some(json) = find_json(reply) else {
    return Vec::new();
  };
  let items = if json.get("scenes").is_some() { array(&json, "scenes") } else { array(&json, "shots") };
  items
    .iter()
    .enumerate()
    .filter_map(|(position, item)| {
      let index = item["index"].as_u64().map_or(position, |i| i as usize);
      let image = text(&item["image"]);
      (!image.is_empty()).then(|| PlannedShot { index, image, motion: text(&item["motion"]), beat: text(&item["beat"]), sing: item["sing"].as_bool().unwrap_or(false), ending: text(&item["ending"]), flows: item["flows"].as_bool().unwrap_or(false), story: text(&item["story"]) })
    })
    .collect()
}

/// Asks for one scene again, in the company of its neighbours so it cuts with them. `before` and
/// `after` are the scenes either side as (opening frame, ending frame), where there are any, and
/// `story` is the scene's place in the story, which the rewrite keeps.
pub fn scene_prompt(brief: &Brief, style: &Style, slot: &Slot, before: Option<(&str, &str)>, after: Option<(&str, &str)>, lip_sync: bool, story: &str, note: &str) -> String {
  let mut prompt = scenes_prompt(brief, style, std::slice::from_ref(slot), lip_sync);
  let mut context = String::new();
  if !story.trim().is_empty() {
    context.push_str(&format!("\nIts place in the story, which it keeps: {}", sentence(story)));
  }
  if let Some((image, ending)) = before {
    context.push_str(&format!("\nThe scene before it opens on: {} It ends on: {}", sentence(image), sentence(ending)));
  }
  if let Some((image, ending)) = after {
    context.push_str(&format!("\nThe scene after it opens on: {} It ends on: {}", sentence(image), sentence(ending)));
  }
  if !context.is_empty() {
    prompt.push_str(&format!("\n\nThis one scene is being written again; the rest of the film stays as it is, so it has to cut with its neighbours:{context}"));
  }
  if !note.trim().is_empty() {
    prompt.push_str(&format!("\n\nThe director asks for this scene: {}", sentence(note)));
  }
  prompt
}

/// Asks for the ending frame of scenes that have none. Each scene is its number, the section it
/// falls in, how long it runs, its opening frame and what moves.
pub fn endings_prompt(brief: &Brief, scenes: &[(usize, String, f64, String, String)]) -> String {
  let mut list = String::new();
  for (index, section, seconds, image, motion) in scenes {
    list.push_str(&format!("{index}. {section} \u{b7} {seconds:.1}s long\n   Opening frame: {}\n   What moves: {}\n", image.trim(), motion.trim()));
  }
  format!(
    "The film is \"{}\". The performer is {}; the venue is {}.\n\nThese scenes each have an opening frame and a movement, and need the frame they end on:\n{list}\n\
     Reply with a JSON object with one key, \"scenes\": an array with one item per scene, in order. Each item has:\n\
     - \"index\": the scene's number from the list.\n\
     - \"ending\": {ENDING_RULES}",
    brief.title.trim(),
    brief.character.name.trim(),
    brief.venue.name.trim()
  )
}

/// The endings a writer described, by scene number.
pub fn parse_endings(reply: &str) -> Vec<(usize, String)> {
  let Some(json) = find_json(reply) else {
    return Vec::new();
  };
  array(&json, "scenes").iter().enumerate().map(|(position, item)| (item["index"].as_u64().map_or(position, |i| i as usize), text(&item["ending"]))).filter(|(_, ending)| !ending.is_empty()).collect()
}

/// An ending frame for a scene the writer gave none, so every scene has one: where its own
/// movement leaves it.
pub fn fallback_ending(image: &str, motion: &str) -> String {
  let (image, motion) = (image.trim().trim_end_matches('.'), motion.trim().trim_end_matches('.'));
  if motion.is_empty() {
    format!("{image}, a moment later: the same place, light and framing, the performer's pose slightly changed.")
  } else {
    format!("The last frame of this movement, in the same place and light as the opening frame: {motion}. The opening frame was: {image}.")
  }
}

/// A scene for a slot the writer left out, so the storyboard has no holes.
pub fn fallback_scene(slot: &Slot) -> PlannedShot {
  let (framing, motion, beat) = match slot.energy {
    Energy::Low => ("A wide shot of the performer standing still in the venue", "The camera drifts slowly toward the performer.", "Still and watchful"),
    Energy::Medium => ("A medium shot of the performer moving through the venue", "The performer walks toward the camera, which tracks backward.", "Driving forward"),
    Energy::High => ("A close, low-angle shot of the performer mid-movement", "The performer lunges at the lens with fast, abrupt movement; the handheld camera shakes.", "Confrontational"),
  };
  let image = format!("{framing}.");
  PlannedShot { index: slot.index, ending: fallback_ending(&image, motion), image, motion: motion.to_owned(), beat: beat.to_owned(), sing: false, flows: false, story: String::new() }
}

/// The writer's reply about a section. A field it left out, emptied or sent as something other
/// than text stays as it was, and a reply that isn't JSON is taken as conversation.
pub fn parse_workshop(reply: &str, fields: &[(String, String)]) -> Revision {
  let Some(json) = find_json(reply) else {
    return Revision { reply: reply.trim().to_owned(), fields: fields.to_vec() };
  };
  let revised = fields.iter().map(|(key, was)| (key.clone(), json.pointer(&format!("/fields/{key}")).map(lines_text).filter(|text| !text.is_empty()).unwrap_or_else(|| was.clone()))).collect();
  Revision { reply: text(&json["reply"]), fields: revised }
}

/// The JSON value in a reply: the whole reply, a fenced block, or the outermost braces or brackets.
pub fn find_json(reply: &str) -> Option<Value> {
  let trimmed = reply.trim();
  if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
    return Some(value);
  }
  let unfenced = trimmed.split("```").nth(1).map(|block| block.trim_start_matches("json").trim());
  if let Some(value) = unfenced.and_then(|block| serde_json::from_str::<Value>(block).ok()) {
    return Some(value);
  }
  [('{', '}'), ('[', ']')].into_iter().find_map(|(open, close)| {
    let (from, to) = (trimmed.find(open)?, trimmed.rfind(close)?);
    (to > from).then(|| serde_json::from_str::<Value>(&trimmed[from..=to]).ok()).flatten()
  })
}

/// The song, the idea behind it and how it sounds, as the director's prompts open.
/// The story as the scene writer is told it: its chapters, or a line asking for one to be shaped
/// first when the brief has none (older briefs, or a writer that left it out).
fn story_lines(brief: &Brief) -> String {
  let chapters: Vec<&Chapter> = brief.story.iter().filter(|c| !c.happens.trim().is_empty()).collect();
  if chapters.is_empty() {
    return "The story: none is written down, so shape one from the arc before you write, in four or five chapters laid over the song's sections, with a situation at the start, a turn, a peak and an ending.".to_owned();
  }
  let mut lines = String::from("The story, in chapters:\n");
  for (n, chapter) in chapters.iter().enumerate() {
    let span = if chapter.span.trim().is_empty() { String::new() } else { format!(" ({})", chapter.span.trim()) };
    lines.push_str(&format!("{}. {}{span}: {}\n", n + 1, chapter.name.trim(), chapter.happens.trim()));
  }
  lines
}

/// The chapters of a story as the writer sent them; those with nothing happening are dropped.
fn parse_story(value: &Value) -> Vec<Chapter> {
  value.as_array().into_iter().flatten().map(|item| Chapter { name: text(&item["name"]), span: text(&item["span"]), happens: text(&item["happens"]) }).filter(|c| !c.happens.is_empty()).collect()
}

fn song_context(idea: &str, draft: &Draft, read: &Read) -> String {
  let mut context = format!("The song is \"{}\".\nThe idea behind it: {}\nMusic direction: {}\n", draft.title.trim(), idea.trim(), draft.style.trim());
  if !read.summary.trim().is_empty() {
    context.push_str(&format!("How the finished track sounds ({}; {}): {}\n", read.mood.trim(), read.genre.trim(), read.summary.trim()));
  }
  context.push_str(&format!("Lyrics:\n{}\n\n", draft.lyrics.trim()));
  context
}

/// The array under `key`, or the value itself when the model replied with a bare array.
fn array(json: &Value, key: &str) -> Vec<Value> {
  json.get(key).and_then(Value::as_array).or_else(|| json.as_array()).cloned().unwrap_or_default()
}

fn energy_word(energy: Energy) -> &'static str {
  match energy {
    Energy::Low => "low",
    Energy::Medium => "medium",
    Energy::High => "high",
  }
}

fn text(value: &Value) -> String {
  value.as_str().unwrap_or_default().trim().to_owned()
}

/// Lines as one string, whether the model sent a string or a list.
fn lines_text(value: &Value) -> String {
  match value {
    Value::String(s) => s.trim().to_owned(),
    Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n").trim().to_owned(),
    _ => String::new(),
  }
}

/// `#rrggbb` from a model's colour, or nothing when it isn't one.
fn hex(value: &Value) -> Option<String> {
  let digits = value.as_str()?.trim().trim_start_matches('#').to_ascii_lowercase();
  (digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{digits}"))
}

/// Seconds from a number, a numeric string, or a `m:ss` clock.
fn seconds(value: &Value) -> Option<f64> {
  if let Some(number) = value.as_f64() {
    return Some(number);
  }
  let text = value.as_str()?.trim();
  match text.split_once(':') {
    Some((minutes, rest)) => Some(minutes.trim().parse::<f64>().ok()? * 60.0 + rest.trim().parse::<f64>().ok()?),
    None => text.trim_end_matches('s').trim().parse().ok(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  mod workshop {
    use super::*;

    #[test]
    fn the_prompt_carries_the_section_the_talk_so_far_and_the_new_request() {
      let fields = vec![("name".to_owned(), "The Sump Vault".to_owned()), ("description".to_owned(), "A flooded \"bunker\".".to_owned())];
      let turns = vec![Turn { from_user: true, text: "Make it colder".into() }, Turn { from_user: false, text: "Done: frost on the beams.".into() }, Turn { from_user: true, text: " Lose the strobe ".into() }];
      let prompt = workshop_prompt("The film is \"Adrift\".", "Venue", &fields, &turns);
      assert!(prompt.contains("The section being worked on: Venue"));
      assert!(prompt.contains(r#""description":"A flooded \"bunker\".""#) && prompt.contains(r#""name":"The Sump Vault""#), "{prompt}");
      assert!(prompt.contains("Director: Make it colder\nYou: Done: frost on the beams.\n"));
      assert!(prompt.contains("The director now says:\nLose the strobe\n"));
      assert!(!workshop_prompt("c", "Venue", &fields, &turns[..1]).contains("The conversation so far"));
    }

    #[test]
    fn a_reply_changes_only_the_fields_it_sends() {
      let fields = vec![("name".to_owned(), "The Sump Vault".to_owned()), ("role".to_owned(), "oppressive".to_owned()), ("description".to_owned(), "A flooded bunker.".to_owned())];
      let reply = r#"```json
{"reply":"Swapped the strobe for a dying lamp.","fields":{"name":"The Sump Vault","description":" A flooded bunker lit by one dying lamp. ","role":"","extra":"ignored"}}
```"#;
      let revision = parse_workshop(reply, &fields);
      assert_eq!(revision.reply, "Swapped the strobe for a dying lamp.");
      assert_eq!(revision.fields, [("name".to_owned(), "The Sump Vault".to_owned()), ("role".to_owned(), "oppressive".to_owned()), ("description".to_owned(), "A flooded bunker lit by one dying lamp.".to_owned())]);
      let chat = parse_workshop("Do you want it wetter or drier?", &fields);
      assert_eq!((chat.reply.as_str(), &chat.fields), ("Do you want it wetter or drier?", &fields));
    }
  }

  mod replies {
    use super::*;

    #[test]
    fn json_is_found_however_its_wrapped() {
      let plain = r#"{"title":"T"}"#;
      let fenced = "Here you go:\n```json\n{\"title\":\"T\"}\n```\nEnjoy!";
      let buried = "Sure. {\"title\":\"T\"} Hope that helps.";
      for reply in [plain, fenced, buried] {
        assert_eq!(find_json(reply).unwrap()["title"], "T", "{reply}");
      }
      assert_eq!(find_json("no json here"), None);
    }

    #[test]
    fn a_song_needs_lyrics() {
      let draft = parse_draft(r#"{"title":" Night Shift ","style":"slow","lyrics":["[Verse]","a","b"]}"#).unwrap();
      assert_eq!(draft, Draft { title: "Night Shift".into(), style: "slow".into(), lyrics: "[Verse]\na\nb".into() });
      assert!(parse_draft(r#"{"title":"T","style":"s","lyrics":""}"#).is_err());
      assert!(parse_draft("I can't help with that").is_err());
    }

    #[test]
    fn a_listeners_report_takes_clock_times_and_skips_bad_rows() {
      let reply = r#"{"mood":"frenetic edge","genre":"big beat, breakbeat","summary":"It punches in.",
        "sections":[{"name":"Intro","start":0,"end":"0:12.5","energy":"low","lyrics":""},{"name":"Verse 1","start":"12.5s","end":40,"lyrics":"a\nb"},{"name":"Broken","start":50,"end":45}],
        "lines":[{"time":"0:13","text":"a"},{"time":15.5,"text":"b"},{"time":"x","text":"c"},{"time":20,"text":""}]}"#;
      let heard = parse_heard(reply);
      assert_eq!(heard.read, Read { mood: "frenetic edge".into(), genre: "big beat, breakbeat".into(), summary: "It punches in.".into() });
      assert_eq!(heard.sections.len(), 2);
      assert_eq!((heard.sections[0].end, heard.sections[0].energy), (12.5, Energy::Low));
      assert_eq!((heard.sections[1].start, heard.sections[1].energy, heard.sections[1].lyrics.as_str()), (12.5, Energy::Medium, "a\nb"));
      assert_eq!(heard.lines, [TimedLine { time: 13.0, text: "a".into() }, TimedLine { time: 15.5, text: "b".into() }]);
      assert_eq!(parse_heard("nothing"), Heard::default());
    }

    #[test]
    fn a_style_keeps_only_real_colours() {
      let reply = r##"{"statement":"High-contrast monochrome.","palette":[{"name":"Pitch Black","hex":"#0A0A0A"},{"name":"Stark White","hex":"FFFFFF"},{"name":"Bad","hex":"black"}],"lighting":"Hard single source.","texture":"Heavy grain.","block":"Raw 16mm black-and-white film."}"##;
      let style = parse_style(reply).unwrap();
      assert_eq!(style.palette, [Swatch { name: "Pitch Black".into(), hex: "#0a0a0a".into() }, Swatch { name: "Stark White".into(), hex: "#ffffff".into() }]);
      assert_eq!(style.block, "Raw 16mm black-and-white film.");
      assert!(parse_style(r#"{"palette":[]}"#).is_err());
    }

    #[test]
    fn a_brief_needs_its_performer() {
      let reply = r#"{"title":"Runtime","logline":"L","drive":"D","vision":"V","editing":"E","motifs":["twitching hands"," ",3],
        "character":{"name":"The Orchestrator","role":"lead vocalist","description":"Wiry, cable hair."},
        "venue":{"name":"Rail Vault","role":"claustrophobic","description":"A brick tunnel."},
        "props":[{"name":"Lanyard","description":"A cracked badge."},{}],
        "story":[{"name":"The summons","span":"Intro and Verse 1","happens":"She finds the badge."},{"name":"Empty","span":"Chorus","happens":""}]}"#;
      let brief = parse_brief(reply).unwrap();
      assert_eq!(brief.motifs, ["twitching hands"]);
      assert_eq!(brief.story, [Chapter { name: "The summons".into(), span: "Intro and Verse 1".into(), happens: "She finds the badge.".into() }]);
      assert_eq!((brief.character.name.as_str(), brief.venue.role.as_str(), brief.props.len()), ("The Orchestrator", "claustrophobic", 1));
      assert!(parse_brief(r#"{"title":"T","character":{"name":"X"}}"#).is_err());
    }

    #[test]
    fn scenes_are_matched_by_index() {
      let reply = r#"{"scenes":[{"index":2,"image":"A","motion":"m","beat":"manic","sing":true,"story":"She finds the badge"},{"image":"B"},{"index":5,"image":""}]}"#;
      let scenes = parse_scenes(reply);
      assert_eq!(scenes.iter().map(|s| (s.index, s.image.as_str(), s.beat.as_str(), s.sing, s.story.as_str())).collect::<Vec<_>>(), [(2, "A", "manic", true, "She finds the badge"), (1, "B", "", false, "")]);
    }

    /// Every scene ends somewhere: the planner is asked for each one's last frame, scenes that
    /// lack one can be asked about on their own, and a scene the writer skips ends where its
    /// own movement leaves it.
    #[test]
    fn every_scene_gets_an_ending_frame() {
      let scenes = parse_scenes(r#"{"scenes":[{"index":0,"image":"A","motion":"m","ending":"A, closer"}]}"#);
      assert_eq!(scenes[0].ending, "A, closer");
      // The writer suggests which scenes flow on from the one before; a cut unless it says so.
      let flowing = parse_scenes(r#"{"scenes":[{"index":0,"image":"A","flows":false},{"index":1,"image":"A, closer","flows":true},{"index":2,"image":"B"}]}"#);
      assert_eq!(flowing.iter().map(|s| s.flows).collect::<Vec<_>>(), [false, true, false]);
      let slot = Slot { index: 3, section: "Verse 1".into(), ..Default::default() };
      assert!(scenes_prompt(&Brief::default(), &Style::default(), &[slot.clone()], false).contains("- \"ending\": the last frame of the scene"));
      assert!(trend_prompt("", "9 November 2026").contains("Today is 9 November 2026") && trend_prompt("sport", "x").contains("this area: sport"));
      assert_eq!(parse_trend(r#"Here: {"about":"Everyone is X","idea":"A song about X.","why_now":"X is all over Y."}"#), Some(("A song about X.".to_owned(), "Everyone is X".to_owned(), "X is all over Y.".to_owned())));
      assert_eq!(parse_trend("nothing"), None);
      let one = scene_prompt(&Brief::default(), &Style::default(), &slot, Some(("A dock.", "The deck.")), None, false, "she finds the badge", "make it rain");
      assert!(one.contains("Its place in the story, which it keeps: she finds the badge.") && one.contains("The scene before it opens on: A dock. It ends on: The deck.") && !one.contains("The scene after") && one.ends_with("The director asks for this scene: make it rain."), "{one}");
      assert!(scenes_prompt(&Brief::default(), &Style::default(), &[slot.clone()], false).contains("- \"flows\": true when the scene carries on from the scene before it without a cut"));
      assert!(!fallback_scene(&slot).ending.is_empty());
      let prompt = endings_prompt(&Brief::default(), &[(3, "Verse 1".into(), 4.0, "A dock, far off.".into(), "The camera pushes in.".into())]);
      assert!(prompt.contains("3. Verse 1 \u{b7} 4.0s long\n   Opening frame: A dock, far off.\n   What moves: The camera pushes in.") && prompt.contains("- \"ending\": the last frame of the scene"), "{prompt}");
      assert_eq!(parse_endings(r#"{"scenes":[{"index":3,"ending":"The dock fills the frame"},{"index":4,"ending":""}]}"#), [(3, "The dock fills the frame".to_owned())]);
      assert_eq!(fallback_ending("A dock.", "The camera pushes in."), "The last frame of this movement, in the same place and light as the opening frame: The camera pushes in. The opening frame was: A dock.");
      assert!(fallback_ending("A dock.", "").starts_with("A dock, a moment later"));
    }
  }

  mod prompts {
    use super::*;

    #[test]
    fn a_rewrite_carries_the_draft_and_the_notes() {
      let draft = Draft { title: "T".into(), style: "fast".into(), lyrics: "[Verse]\nold line".into() };
      let prompt = song_prompt("an idea", "make the chorus shorter", Some(&draft), SongLength::TwoMinutes);
      assert!(prompt.contains("old line") && prompt.contains("make the chorus shorter") && prompt.contains("Rewrite the song"));
      assert!(song_prompt("an idea", "", None, SongLength::TwoMinutes).contains("Write the song."));
      // The length asked for reaches the writer, who sets it by how much there is to sing.
      assert!(song_prompt("an idea", "", None, SongLength::Minute).ends_with("Aim for a song of about one minute: a short intro, one verse and one chorus."));
      assert!(song_prompt("an idea", "", None, SongLength::Clip).contains("four lines at most"));
    }

    #[test]
    fn the_style_follows_the_artists_direction_and_the_read() {
      let draft = Draft { title: "T".into(), style: "fast".into(), lyrics: "la".into() };
      let read = Read { mood: "frenetic".into(), genre: "big beat".into(), summary: "It punches in.".into() };
      let prompt = style_prompt("an idea", &draft, &read, "black and white, a rail tunnel");
      assert!(prompt.contains("How the finished track sounds (frenetic; big beat): It punches in."));
      assert!(prompt.contains("black and white, a rail tunnel") && prompt.contains("takes priority"));
      assert!(!style_prompt("an idea", &draft, &Read::default(), "").contains("takes priority"));
    }

    #[test]
    fn the_scene_list_names_every_slot() {
      let slots = [Slot { index: 0, start: 0.0, end: 3.4, section: "Intro".into(), energy: Energy::Low, lyric: String::new() }, Slot { index: 1, start: 3.4, end: 5.1, section: "Chorus".into(), energy: Energy::High, lyric: "a / b".into() }];
      let brief = Brief { title: "Runtime".into(), props: vec![Subject { name: "Lanyard".into(), role: String::new(), description: "a cracked badge".into() }], ..Default::default() };
      let style = Style { block: "grainy".into(), ..Default::default() };
      let prompt = scenes_prompt(&brief, &style, &slots, false);
      assert!(prompt.contains("can't lip-sync") && !prompt.contains("\"sing\""));
      let singing = scenes_prompt(&brief, &style, &slots, true);
      assert!(singing.contains("- \"sing\": true or false") && singing.contains("the mouth clearly visible") && !singing.contains("can't lip-sync"));
      assert!(prompt.contains("0. Intro \u{b7} 3.4s long \u{b7} energy low\n"));
      assert!(prompt.contains("1. Chorus \u{b7} 1.7s long \u{b7} energy high \u{b7} sung: a / b\n"));
      assert!(prompt.contains("cut into 2 scenes") && prompt.contains("Props: Lanyard (a cracked badge)") && prompt.contains("The look: grainy"));
    }

    /// The scenes are written to the brief's story, chapter by chapter, each adding something
    /// new; a brief without one has the writer shape one first.
    #[test]
    fn the_scenes_follow_the_story() {
      let slots = [Slot { index: 0, section: "Intro".into(), ..Default::default() }];
      let chapters = vec![Chapter { name: "The summons".into(), span: "Intro and Verse 1".into(), happens: "She finds the badge.".into() }, Chapter { name: "The climb".into(), span: String::new(), happens: "She climbs out.".into() }];
      let prompt = scenes_prompt(&Brief { story: chapters, ..Default::default() }, &Style::default(), &slots, false);
      assert!(prompt.contains("The story, in chapters:\n1. The summons (Intro and Verse 1): She finds the badge.\n2. The climb: She climbs out.\n"), "{prompt}");
      assert!(prompt.contains("- \"story\": what this scene adds to the story") && prompt.contains("Every scene shows something new") && prompt.contains("the picture has moved on"));
      let bare = scenes_prompt(&Brief::default(), &Style::default(), &slots, false);
      assert!(bare.contains("The story: none is written down, so shape one from the arc before you write"));
      assert!(brief_prompt("idea", &Draft::default(), &Read::default(), &Style::default()).contains("- \"story\": the story the film tells, as an array of four or five chapters"));
    }
  }

  #[test]
  fn skipped_slots_get_a_scene_that_fits_their_energy() {
    let slot = Slot { index: 7, energy: Energy::High, ..Default::default() };
    let scene = fallback_scene(&slot);
    assert_eq!(scene.index, 7);
    assert!(scene.motion.contains("lunges"));
  }
}
