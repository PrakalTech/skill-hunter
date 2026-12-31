//! Demos on the cards: a picture, or a small silent clip of at most 12 seconds.
use crate::library::{Library, edit_card};
use crate::store::{lock, text};
use crate::{Ctx, Res, now, quiet, run, which};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn kind(head: &[u8]) -> Option<&'static str> {
    let at = |i: usize, sign: &[u8]| head.get(i..i + sign.len()) == Some(sign);
    if at(0, b"\x89PNG\r\n\x1a\n") { Some("png") } else if at(0, b"\xff\xd8\xff") { Some("jpg") } else if at(0, b"GIF8") { Some("gif") }
    else if at(8, b"WEBP") { Some("webp") } else if at(4, b"ftyp") { Some("mp4") } else if at(0, b"\x1a\x45\xdf\xa3") { Some("webm") } else { None }
}

pub fn picture_size(d: &[u8], kind: &str) -> (u32, u32) {
    let n = |i: usize, len: usize, big: bool| -> u32 { d.get(i..i + len).map(|b| if big { b.iter().fold(0, |a, x| a << 8 | *x as u32) } else { b.iter().rev().fold(0, |a, x| a << 8 | *x as u32) }).unwrap_or(0) };
    match kind {
        "png" => return (n(16, 4, true), n(20, 4, true)),
        "gif" => return (n(6, 2, false), n(8, 2, false)),
        _ => {}
    }
    let mut i = 2;
    while i + 9 < d.len() && d[i] == 0xff {
        let mark = d[i + 1];
        if mark == 0xff { i += 1; continue }
        if (0xc0..=0xcf).contains(&mark) && ![0xc4, 0xc8, 0xcc].contains(&mark) { return (n(i + 7, 2, true), n(i + 5, 2, true)); }
        i += 2 + n(i + 2, 2, true) as usize;
    }
    (0, 0)
}

fn ffmpeg(args: &[&str]) -> Res<()> {
    let program = which("ffmpeg").ok_or("Clips and webp pictures need ffmpeg, a free program that is not on this PC. Use a png or jpg picture, or install ffmpeg from ffmpeg.org")?;
    let mut c = quiet(program);
    c.args(["-y", "-v", "error", "-protocol_whitelist", "file"]).args(args);
    run(c, None, Duration::from_secs(150)).map(|_| ()).map_err(|e| format!("ffmpeg could not read that file: {e}"))
}

/// Copies a picture, or makes the small clip and a still. The original file is not changed.
fn prepare(ctx: &Ctx, id: &str, file: &Path) -> Res<Value> {
    if !file.is_absolute() || !file.is_file() { return Err("file must be the full path of a clip or picture on this PC".into()); }
    let file = dunce::canonicalize(file).map_err(|e| e.to_string())?;
    let mut head = [0u8; 16];
    std::io::Read::read(&mut std::fs::File::open(&file).map_err(|e| e.to_string())?, &mut head).map_err(|e| e.to_string())?;
    let mut kind = kind(&head).ok_or("That is not a clip or picture Skill Hunter can use. Use mp4, mov, webm, gif, png, jpg or webp")?;
    let media = ctx.lib.join("media");
    std::fs::create_dir_all(&media).map_err(|e| e.to_string())?;
    let name = |end: &str| format!("demo-{id}{end}");
    let path = |end: &str| media.join(name(end)).to_string_lossy().into_owned();
    let input = file.to_string_lossy().into_owned();
    let (mut src, poster);
    if matches!(kind, "mp4" | "webm") || kind == "gif" && which("ffmpeg").is_some() {
        let (part, still) = (path(".part.mp4"), path(".part.jpg"));
        let made = ffmpeg(&["-i", &input, "-t", "12", "-an", "-sn", "-map", "0:v:0", "-vf", "scale='min(720,iw)':-2,pad=ceil(iw/2)*2:ceil(ih/2)*2", "-r", "30", "-c:v", "libx264", "-crf", "26", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &part]).and_then(|()| {
            let _ = ffmpeg(&["-ss", "1.5", "-i", &part, "-frames:v", "1", "-update", "1", &still]);
            if !Path::new(&still).exists() { ffmpeg(&["-i", &part, "-frames:v", "1", "-update", "1", &still])?; } // shorter than 1.5 seconds
            std::fs::rename(&part, path(".mp4")).and_then(|()| std::fs::rename(&still, path(".jpg"))).map_err(|e| format!("Could not save the demo: {e}"))
        });
        let _ = (std::fs::remove_file(&part), std::fs::remove_file(&still));
        made?;
        (src, poster, kind) = (name(".mp4"), name(".jpg"), "jpg");
    } else {
        if file.metadata().map(|m| m.len()).unwrap_or(0) > 10_000_000 { return Err("That picture is over 10 MB. Use a smaller one".into()); }
        src = String::new();
        if kind == "webp" {
            ffmpeg(&["-i", &input, "-frames:v", "1", "-update", "1", &path(".jpg")])?;
            (poster, kind) = (name(".jpg"), "jpg");
        } else {
            poster = name(&format!(".{kind}"));
            let to = media.join(&poster);
            if dunce::canonicalize(&to).ok().as_ref() != Some(&file) { std::fs::copy(&file, &to).map_err(|e| format!("Could not save the picture: {e}"))?; }
        }
    }
    let (w, h) = picture_size(&std::fs::read(media.join(&poster)).map_err(|e| e.to_string())?, kind);
    if w == 0 || h == 0 { return Err("The size of that picture could not be read. Try a png".into()); }
    let at = now();
    let link = |n: &str| format!("/media/{}?{at}", crate::online::encode(n));
    if !src.is_empty() { src = link(&src); }
    let ratio = ((h as f64 / w as f64).clamp(0.4, 2.2) * 10000.0).round() / 10000.0;
    Ok(json!({"src": src, "poster": link(&poster), "ratio": ratio}))
}

pub fn attach(ctx: &Ctx, skill: &str, file: &Path, who: &str) -> Res<Value> {
    let id = text(Library::open(ctx)?.skill(skill)?, "id").to_string();
    let clip = prepare(ctx, &id, file)?; // can take a while, so the gallery stays free meanwhile
    {
        let _held = lock(ctx)?;
        edit_card(ctx, &id, json!({"clip": clip}).as_object().cloned().unwrap())?;
    }
    Library::open(ctx)?.save(format!("{who} added a demo to {id}"))?;
    Ok(json!({"result": "Demo added. The original file was not changed.", "skill": id}))
}
