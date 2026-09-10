#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::Duration,
};

fn main() -> eframe::Result {
    eframe::run_native(
        "YT DL Portable",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([460.0, 460.0])
                .with_min_inner_size([420.0, 440.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(Downloader::new()))
        }),
    )
}

enum DownloadEvent {
    Output(String),
    Finished(Result<(), String>),
}

struct Downloader {
    root: PathBuf,
    link: String,
    download_video: bool,
    download_audio: bool,
    events: Option<Receiver<DownloadEvent>>,
    status: String,
    failed: bool,
    log: VecDeque<String>,
}

impl Downloader {
    fn new() -> Self {
        let root = std::env::current_exe()
            .expect("Não foi possível localizar o aplicativo")
            .parent()
            .expect("Executável sem pasta")
            .to_path_buf();
        Self {
            root,
            link: String::new(),
            download_video: true,
            download_audio: false,
            events: None,
            status: "Cole um link para começar.".into(),
            failed: false,
            log: VecDeque::new(),
        }
    }

    fn validate_download_request(&self) -> Result<(), String> {
        if !self.download_video && !self.download_audio {
            return Err("Selecione vídeo, áudio ou as duas opções.".into());
        }
        let url = url::Url::parse(self.link.trim())
            .map_err(|_| "Informe um link HTTP ou HTTPS válido.".to_string())?;
        if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
            return Err("Informe um link HTTP ou HTTPS válido.".into());
        }
        let missing: Vec<_> = ["yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe", "deno.exe"]
            .into_iter()
            .filter(|name| !self.root.join("bin").join(name).is_file())
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "Faltam arquivos em bin: {}. Gere o pacote com scripts/package.ps1.",
                missing.join(", ")
            ));
        }
        Ok(())
    }

    fn start_download(&mut self) {
        if let Err(error) = self.validate_download_request() {
            self.status = error;
            self.failed = true;
            return;
        }
        let (sender, receiver) = mpsc::sync_channel(256);
        let root = self.root.clone();
        let link = self.link.trim().to_owned();
        let video = self.download_video;
        let audio = self.download_audio;
        self.log.clear();
        self.status = "Iniciando download…".into();
        self.failed = false;
        self.events = Some(receiver);
        thread::spawn(move || {
            let result = download(root, link, video, audio, &sender);
            let _ = sender.send(DownloadEvent::Finished(result));
        });
    }

    fn receive_events(&mut self) {
        let mut finished = false;
        if let Some(receiver) = &self.events {
            // Limit work per frame so a noisy subprocess cannot freeze the interface.
            for _ in 0..256 {
                match receiver.try_recv() {
                    Ok(DownloadEvent::Output(line)) => {
                        self.status.clone_from(&line);
                        self.log.push_back(line);
                        if self.log.len() > 200 {
                            self.log.pop_front();
                        }
                    }
                    Ok(DownloadEvent::Finished(result)) => {
                        self.failed = result.is_err();
                        self.status = match result {
                            Ok(()) => "Concluído! Arquivos salvos na pasta Downloads.".into(),
                            Err(error) => error,
                        };
                        finished = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.status = "O processo foi interrompido inesperadamente.".into();
                        self.failed = true;
                        finished = true;
                        break;
                    }
                }
            }
        }
        if finished {
            self.events = None;
        }
    }
}

impl eframe::App for Downloader {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive_events();
        let busy = self.events.is_some();
        if busy {
            ctx.request_repaint_after(Duration::from_millis(100));
            if ctx.input(|input| input.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.status = "Aguarde o download terminar para fechar o aplicativo.".into();
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(22.0))
            .show(ctx, |ui| {
                ui.heading("YT DL Portable");
                ui.label(egui::RichText::new("Vídeo e áudio, direto para sua pasta.").weak());
                ui.add_space(20.0);
                ui.label("Link do vídeo");
                ui.add_enabled_ui(!busy, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.link)
                            .hint_text("https://www.youtube.com/watch?v=…")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(14.0);
                    ui.checkbox(&mut self.download_video, "Baixar vídeo (MP4 / H.264 + AAC)");
                    ui.checkbox(&mut self.download_audio, "Baixar somente áudio (MP3)");
                });
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Marque os dois para salvar MP4 + MP3 separado.")
                        .small()
                        .weak(),
                );
                ui.add_space(14.0);
                let valid = self.validate_download_request().is_ok();
                if ui
                    .add_enabled(
                        !busy && valid,
                        egui::Button::new("Baixar")
                            .min_size(egui::vec2(ui.available_width(), 36.0)),
                    )
                    .clicked()
                {
                    self.start_download();
                }
                if !busy
                    && !valid
                    && (!self.link.trim().is_empty()
                        || (!self.download_video && !self.download_audio))
                {
                    if let Err(reason) = self.validate_download_request() {
                        ui.label(
                            egui::RichText::new(reason)
                                .small()
                                .color(egui::Color32::LIGHT_RED),
                        );
                    }
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if busy {
                        ui.spinner();
                    }
                    let color = if self.failed {
                        egui::Color32::LIGHT_RED
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.add(
                        egui::Label::new(egui::RichText::new(&self.status).color(color)).truncate(),
                    )
                    .on_hover_text(&self.status);
                });
                ui.add_space(8.0);
                if ui.button("Abrir pasta Downloads").clicked() {
                    let folder = self.root.join("Downloads");
                    let result = std::fs::create_dir_all(&folder).and_then(|()| {
                        Command::new("explorer.exe").arg(folder).spawn().map(|_| ())
                    });
                    if let Err(error) = result {
                        self.status = format!("Não foi possível abrir a pasta: {error}");
                        self.failed = true;
                    }
                }
                ui.label(
                    egui::RichText::new("Salvo ao lado do aplicativo, com o título original.")
                        .small()
                        .weak(),
                );
                ui.add_space(8.0);
                egui::CollapsingHeader::new("Detalhes do download").show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(ui.available_height().max(40.0))
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.log {
                                ui.label(egui::RichText::new(line).monospace().size(11.0));
                            }
                        });
                });
            });
    }
}

fn download(
    root: PathBuf,
    link: String,
    video: bool,
    audio: bool,
    sender: &SyncSender<DownloadEvent>,
) -> Result<(), String> {
    let output = root.join("Downloads");
    let temporary = root.join("data").join("tmp");
    let downloaded_path =
        temporary.join(format!("downloaded-video-path-{}.txt", std::process::id()));
    for folder in [&output, &temporary, &root.join("data").join("deno")] {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("Não foi possível criar {}: {error}", folder.display()))?;
    }
    for (enabled, audio_only) in [(video, false), (audio, true)] {
        if !enabled {
            continue;
        }
        let phase = if audio_only { "áudio" } else { "vídeo" };
        let destination = output.join(if audio_only { "Audio" } else { "Videos" });
        std::fs::create_dir_all(&destination)
            .map_err(|error| format!("Não foi possível criar a pasta de {phase}: {error}"))?;
        let _ = sender.send(DownloadEvent::Output(format!("Baixando {phase}…")));
        let mut command = Command::new(root.join("bin").join("yt-dlp.exe"));
        command
            .current_dir(&root)
            .env("TEMP", &temporary)
            .env("TMP", &temporary)
            .env("DENO_DIR", root.join("data").join("deno"))
            .args([
                "--ignore-config",
                "--no-playlist",
                "--no-cache-dir",
                "--check-formats",
                "--no-colors",
                "--newline",
                "--encoding",
                "utf-8",
                "--windows-filenames",
                "--no-overwrites",
                "--socket-timeout",
                "30",
                "--retries",
                "3",
                "--extractor-retries",
                "3",
                "--fragment-retries",
                "3",
                "--abort-on-unavailable-fragments",
            ])
            .arg("--ffmpeg-location")
            .arg(root.join("bin"))
            .arg("--no-js-runtimes")
            .arg("--js-runtimes")
            .arg(format!(
                "deno:{}",
                root.join("bin").join("deno.exe").display()
            ))
            .arg("--paths")
            .arg(&destination)
            .args(["--output", "%(title).180B.%(ext)s"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if audio_only {
            command.args([
                "--format",
                "bestaudio/best",
                "--extract-audio",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "0",
            ]);
        } else {
            // Record the actual path, including when yt-dlp reuses an existing MP4.
            std::fs::write(&downloaded_path, b"")
                .map_err(|error| format!("Não foi possível preparar o download: {error}"))?;
            command
                .arg("--print-to-file")
                .arg("after_move:%(filepath)s")
                .arg(&downloaded_path);
            command.args([
                "--format",
                // Select an accessible source independently of the final playback codecs.
                "bestvideo*+bestaudio/best",
                "--merge-output-format",
                "mp4/mkv",
                "--recode-video",
                "mp4",
            ]);
        }
        command.arg("--").arg(&link);
        run_media_process(&mut command, sender, phase)?;
        if !audio_only {
            let recorded_path = std::fs::read_to_string(&downloaded_path)
                .map_err(|error| format!("Não foi possível localizar o vídeo baixado: {error}"))?;
            let video_path = PathBuf::from(recorded_path.trim_end_matches(['\r', '\n']));
            if !video_path.is_file() {
                return Err("O yt-dlp não informou um arquivo de vídeo válido.".into());
            }
            ensure_compatible_mp4(&root, &video_path, sender)?;
        }
    }
    Ok(())
}

fn hide_process_window(command: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
}

fn run_media_process(
    command: &mut Command,
    sender: &SyncSender<DownloadEvent>,
    phase: &str,
) -> Result<(), String> {
    hide_process_window(command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("Não foi possível iniciar {phase}: {error}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or("Saída do processo indisponível")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Saída de erros do processo indisponível")?;
    let stdout_sender = sender.clone();
    let stderr_sender = sender.clone();
    let stdout_thread = thread::spawn(move || forward_output(stdout, stdout_sender));
    let stderr_thread = thread::spawn(move || forward_output(stderr, stderr_sender));
    let status = child
        .wait()
        .map_err(|error| format!("Falha ao aguardar {phase}: {error}"))?;
    let stdout_error = stdout_thread.join().unwrap_or_default();
    let stderr_error = stderr_thread.join().unwrap_or_default();
    if !status.success() {
        if let Some(error) = stderr_error.or(stdout_error) {
            return Err(format!("Falha em {phase}: {error}"));
        }
        return Err(format!(
            "Falha em {phase}. Consulte os detalhes abaixo. Arquivos já concluídos foram mantidos."
        ));
    }
    Ok(())
}

fn probe_stream(root: &Path, video: &Path, selector: &str) -> Result<String, String> {
    let mut command = Command::new(root.join("bin/ffprobe.exe"));
    command
        .args([
            "-v",
            "error",
            "-select_streams",
            selector,
            "-show_entries",
            "stream=codec_name,pix_fmt",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(video)
        .stdin(Stdio::null());
    hide_process_window(&mut command);
    let output = command
        .output()
        .map_err(|error| format!("Não foi possível verificar o codec: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Falha ao verificar o codec: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn has_compatible_video_stream(stream: &str) -> bool {
    stream.lines().any(|line| line == "codec_name=h264")
        && stream.lines().any(|line| line == "pix_fmt=yuv420p")
}

fn has_compatible_audio_stream(stream: &str) -> bool {
    stream.lines().any(|line| line == "codec_name=aac")
}

fn ensure_compatible_mp4(
    root: &Path,
    video: &Path,
    sender: &SyncSender<DownloadEvent>,
) -> Result<(), String> {
    let video_compatible = has_compatible_video_stream(&probe_stream(root, video, "v:0")?);
    let audio_compatible = has_compatible_audio_stream(&probe_stream(root, video, "a:0")?);
    if video_compatible && audio_compatible {
        return Ok(());
    }
    let _ = sender.send(DownloadEvent::Output(
        "Convertendo para MP4 compatível (H.264 + AAC)…".into(),
    ));
    // Keep the original intact until conversion and codec verification both succeed.
    let converted = root
        .join("data/tmp")
        .join(format!("compatible-video-{}.mp4", std::process::id()));
    let mut command = Command::new(root.join("bin/ffmpeg.exe"));
    command
        .args(["-hide_banner", "-nostdin", "-y", "-i"])
        .arg(video)
        .args(["-map", "0:v:0", "-map", "0:a:0"]);
    if video_compatible {
        command.args(["-c:v", "copy"]);
    } else {
        command.args([
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
        ]);
    }
    if audio_compatible {
        command.args(["-c:a", "copy"]);
    } else {
        command.args(["-c:a", "aac", "-b:a", "192k", "-ac", "2"]);
    }
    command
        .args(["-movflags", "+faststart", "-progress", "pipe:1", "-nostats"])
        .arg(&converted);
    run_media_process(&mut command, sender, "conversão H.264 + AAC")?;
    if !has_compatible_video_stream(&probe_stream(root, &converted, "v:0")?)
        || !has_compatible_audio_stream(&probe_stream(root, &converted, "a:0")?)
    {
        return Err("A conversão não produziu H.264 + AAC. O vídeo original foi mantido.".into());
    }
    std::fs::rename(&converted, video).map_err(|error| {
        format!("Não foi possível substituir o vídeo pela versão compatível: {error}")
    })?;
    Ok(())
}

fn forward_output(reader: impl std::io::Read, sender: SyncSender<DownloadEvent>) -> Option<String> {
    let mut last_error = None;
    for line in BufReader::new(reader).split(b'\n') {
        let Ok(bytes) = line else {
            break;
        };
        let line = String::from_utf8_lossy(&bytes).trim().to_owned();
        if let Some(error) = line.strip_prefix("ERROR:") {
            last_error = Some(error.trim().to_owned());
        }
        if !line.is_empty() && sender.send(DownloadEvent::Output(line)).is_err() {
            break;
        }
    }
    last_error
}
