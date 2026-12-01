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

const ACCENT: egui::Color32 = egui::Color32::from_rgb(99, 219, 188);
const TEXT: egui::Color32 = egui::Color32::from_rgb(235, 240, 245);
const MUTED: egui::Color32 = egui::Color32::from_rgb(164, 178, 190);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(30, 38, 45);
const BORDER: egui::Color32 = egui::Color32::from_rgb(66, 80, 92);

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png"))
        .expect("Ícone do aplicativo inválido");
    eframe::run_native(
        "YT DL Portable",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([560.0, 720.0])
                .with_min_inner_size([480.0, 620.0])
                .with_icon(icon),
            ..Default::default()
        },
        Box::new(|cc| {
            configure_interface(&cc.egui_ctx);
            Ok(Box::new(Downloader::new(&cc.egui_ctx)))
        }),
    )
}

fn configure_interface(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(21, 27, 33);
    visuals.override_text_color = Some(TEXT);
    visuals.weak_text_color = Some(MUTED);
    visuals.extreme_bg_color = egui::Color32::from_rgb(15, 21, 26);
    visuals.faint_bg_color = SURFACE;
    visuals.selection.bg_fill = egui::Color32::from_rgb(43, 99, 87);
    visuals.selection.stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.5, TEXT);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(43, 57, 65);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, TEXT);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(40, 78, 70);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5, ACCENT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, TEXT);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.noninteractive,
    ] {
        widget.corner_radius = egui::CornerRadius::same(8);
    }
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 7.0);
        style.spacing.button_padding = egui::vec2(16.0, 10.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.icon_width = 20.0;
        style.spacing.icon_width_inner = 12.0;
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(25.0));
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(13.0));
    });
}

fn load_icon_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let icon = eframe::icon_data::from_png_bytes(bytes).expect("Ícone inválido");
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        ),
        egui::TextureOptions::LINEAR,
    )
}

enum DownloadEvent {
    Output(String),
    Finished(Result<(), String>),
}

struct Downloader {
    root: PathBuf,
    download_directory: PathBuf,
    app_icon: egui::TextureHandle,
    download_icon: egui::TextureHandle,
    folder_icon: egui::TextureHandle,
    link: String,
    download_video: bool,
    download_audio: bool,
    events: Option<Receiver<DownloadEvent>>,
    status: String,
    failed: bool,
    log: VecDeque<String>,
}

impl Downloader {
    fn new(ctx: &egui::Context) -> Self {
        let root = std::env::current_exe()
            .expect("Não foi possível localizar o aplicativo")
            .parent()
            .expect("Executável sem pasta")
            .to_path_buf();
        let download_directory = std::fs::read_to_string(root.join("data/download-directory.txt"))
            .ok()
            .map(|path| PathBuf::from(path.trim_end_matches(['\r', '\n'])))
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| root.join("Downloads"));
        Self {
            root,
            download_directory,
            app_icon: load_icon_texture(ctx, "app-icon", include_bytes!("../assets/app-icon.png")),
            download_icon: load_icon_texture(
                ctx,
                "download-icon",
                include_bytes!("../assets/download.png"),
            ),
            folder_icon: load_icon_texture(
                ctx,
                "folder-icon",
                include_bytes!("../assets/folder.png"),
            ),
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
        let destination = self.download_directory.clone();
        let link = self.link.trim().to_owned();
        let video = self.download_video;
        let audio = self.download_audio;
        self.log.clear();
        self.status = "Iniciando download…".into();
        self.failed = false;
        self.events = Some(receiver);
        thread::spawn(move || {
            let result = download(root, destination, link, video, audio, &sender);
            let _ = sender.send(DownloadEvent::Finished(result));
        });
    }

    fn choose_download_directory(&mut self, frame: &eframe::Frame) {
        #[cfg(target_os = "windows")]
        if let Some(directory) = rfd::FileDialog::new()
            .set_title("Escolha a pasta dos downloads")
            .set_directory(&self.download_directory)
            .set_parent(frame)
            .pick_folder()
        {
            let configuration_directory = self.root.join("data");
            let result = std::fs::create_dir_all(&configuration_directory).and_then(|()| {
                std::fs::write(
                    configuration_directory.join("download-directory.txt"),
                    directory.to_string_lossy().as_bytes(),
                )
            });
            self.download_directory = directory;
            match result {
                Ok(()) => {
                    self.status = "Pasta de downloads atualizada.".into();
                    self.failed = false;
                }
                Err(error) => {
                    self.status = format!(
                        "Pasta alterada para esta sessão, mas não foi possível salvar a preferência: {error}"
                    );
                    self.failed = true;
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = frame;
            self.status = "O seletor de pastas está disponível no Windows.".into();
            self.failed = true;
        }
    }

    fn open_download_directory(&mut self) {
        let result = std::fs::create_dir_all(&self.download_directory).and_then(|()| {
            Command::new("explorer.exe")
                .arg(&self.download_directory)
                .spawn()
                .map(|_| ())
        });
        if let Err(error) = result {
            self.status = format!("Não foi possível abrir a pasta: {error}");
            self.failed = true;
        }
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
                            Ok(()) => "Concluído! Arquivos salvos na pasta escolhida.".into(),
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
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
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
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(28.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("main-content")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.image((self.app_icon.id(), egui::vec2(56.0, 56.0)));
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.heading("YT DL Portable");
                                ui.label(
                                    egui::RichText::new("Seus vídeos e músicas, sempre por perto.")
                                        .weak(),
                                );
                            });
                        });
                        ui.add_space(22.0);
                        ui.label(egui::RichText::new("Link do vídeo ou da playlist").strong());
                        ui.add_enabled_ui(!busy, |ui| {
                            let link_label = ui.add(
                                egui::TextEdit::singleline(&mut self.link)
                                    .hint_text("Cole o link aqui…")
                                    .font(egui::FontId::proportional(16.0))
                                    .margin(egui::Margin::symmetric(14, 12))
                                    .desired_width(f32::INFINITY),
                            );
                            link_label.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::TextEdit,
                                    !busy,
                                    "Link do vídeo ou da playlist",
                                )
                            });
                            ui.label(
                                egui::RichText::new(
                                    "Playlists ganham uma pasta com o nome da lista.",
                                )
                                .small()
                                .weak(),
                            );
                            ui.add_space(12.0);
                            ui.label(egui::RichText::new("O que você quer baixar?").strong());
                            ui.checkbox(&mut self.download_video, "Vídeo em MP4  ·  H.264 + AAC");
                            ui.checkbox(
                                &mut self.download_audio,
                                "Áudio em MP3  ·  melhor qualidade",
                            );
                        });
                        ui.label(
                            egui::RichText::new(
                                "Selecione os dois para salvar vídeo e áudio separados.",
                            )
                            .small()
                            .weak(),
                        );
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("Pasta de downloads").strong());
                        egui::Frame::new()
                            .fill(SURFACE)
                            .corner_radius(8)
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(
                                            self.download_directory.display().to_string(),
                                        )
                                        .size(14.0),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(self.download_directory.display().to_string());
                            });
                        ui.add_enabled_ui(!busy, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::image_and_text(
                                            egui::Image::new((
                                                self.folder_icon.id(),
                                                egui::vec2(18.0, 18.0),
                                            )),
                                            "Escolher pasta",
                                        )
                                        .min_size(egui::vec2(0.0, 38.0)),
                                    )
                                    .clicked()
                                {
                                    self.choose_download_directory(frame);
                                }
                                if ui
                                    .add(
                                        egui::Button::new("Abrir pasta")
                                            .min_size(egui::vec2(0.0, 38.0)),
                                    )
                                    .clicked()
                                {
                                    self.open_download_directory();
                                }
                            });
                        });
                        ui.add_space(16.0);
                        let validation = self.validate_download_request();
                        let valid = validation.is_ok();
                        let ready = !busy && valid;
                        let button_color = if ready { ACCENT } else { SURFACE };
                        let text_color = if ready {
                            egui::Color32::from_rgb(16, 42, 35)
                        } else {
                            MUTED
                        };
                        let title = if busy {
                            "Baixando…"
                        } else {
                            "Baixar arquivos"
                        };
                        if ui
                            .add_enabled(
                                ready,
                                egui::Button::image_and_text(
                                    egui::Image::new((
                                        self.download_icon.id(),
                                        egui::vec2(20.0, 20.0),
                                    ))
                                    .tint(text_color),
                                    egui::RichText::new(title).strong().color(text_color),
                                )
                                .fill(button_color)
                                .min_size(egui::vec2(ui.available_width(), 48.0)),
                            )
                            .clicked()
                        {
                            self.start_download();
                        }
                        if !busy
                            && (!self.link.trim().is_empty()
                                || (!self.download_video && !self.download_audio))
                        {
                            if let Err(reason) = validation {
                                ui.colored_label(egui::Color32::LIGHT_RED, reason);
                            }
                        }
                        ui.add_space(12.0);
                        egui::Frame::new()
                            .fill(SURFACE)
                            .corner_radius(8)
                            .inner_margin(14.0)
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    if busy {
                                        ui.spinner();
                                    }
                                    let color = if self.failed {
                                        egui::Color32::LIGHT_RED
                                    } else {
                                        MUTED
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&self.status)
                                                .size(14.0)
                                                .color(color),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&self.status);
                                });
                            });
                        ui.add_space(8.0);
                        egui::CollapsingHeader::new("Detalhes do download").show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("download-log")
                                .max_height(180.0)
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    if self.log.is_empty() {
                                        ui.label(
                                            egui::RichText::new(
                                                "O andamento e os detalhes aparecem aqui.",
                                            )
                                            .small()
                                            .weak(),
                                        );
                                    }
                                    for line in &self.log {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(line).monospace().size(12.0),
                                            )
                                            .wrap(),
                                        );
                                    }
                                });
                        });
                    });
            });
    }
}

fn download(
    root: PathBuf,
    output: PathBuf,
    link: String,
    video: bool,
    audio: bool,
    sender: &SyncSender<DownloadEvent>,
) -> Result<(), String> {
    let temporary = root.join("data").join("tmp");
    let downloaded_path =
        temporary.join(format!("downloaded-media-path-{}.txt", std::process::id()));
    for folder in [&output, &temporary, &root.join("data").join("deno")] {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("Não foi possível criar {}: {error}", folder.display()))?;
    }
    for (enabled, audio_only) in [(video, false), (audio, true)] {
        if !enabled {
            continue;
        }
        let phase = if audio_only { "áudio" } else { "vídeo" };
        let media_folder = if audio_only { "Audio" } else { "Videos" };
        // Keep the path relative when a single video has no playlist metadata.
        let output_template = format!(
            "./%(playlist_title,playlist_id|).100B/{media_folder}/%(playlist_index&{{:03d}} - |)s%(title).180B.%(ext)s"
        );
        std::fs::write(&downloaded_path, b"")
            .map_err(|error| format!("Não foi possível preparar o download: {error}"))?;
        let _ = sender.send(DownloadEvent::Output(format!("Baixando {phase}…")));
        let mut command = Command::new(root.join("bin").join("yt-dlp.exe"));
        command
            .current_dir(&root)
            .env("TEMP", &temporary)
            .env("TMP", &temporary)
            .env("DENO_DIR", root.join("data").join("deno"))
            .args([
                "--ignore-config",
                "--yes-playlist",
                "--no-abort-on-error",
                "--no-simulate",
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
            .arg(&output)
            .arg("--output")
            .arg(&output_template)
            .arg("--print-to-file")
            .arg("after_move:%(filepath)s")
            .arg(&downloaded_path)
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
        let download_result = run_media_process(&mut command, sender, phase);
        let recorded_paths = std::fs::read_to_string(&downloaded_path)
            .map_err(|error| format!("Não foi possível localizar os arquivos baixados: {error}"))?;
        let mut completed_files = 0;
        for recorded_path in recorded_paths.lines().filter(|path| !path.is_empty()) {
            let media_path = PathBuf::from(recorded_path);
            if !media_path.is_file() {
                return Err(format!(
                    "O yt-dlp não informou um arquivo válido: {}",
                    media_path.display()
                ));
            }
            if !audio_only {
                // Every completed playlist item needs the same playback guarantees as a single video,
                // including items downloaded before another entry failed.
                ensure_compatible_mp4(&root, &media_path, sender)?;
            }
            completed_files += 1;
        }
        download_result?;
        if completed_files == 0 {
            return Err(format!(
                "Nenhum arquivo de {phase} disponível para baixar nesse link."
            ));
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
    // Keep conversion on the destination drive so replacing the original is atomic,
    // even when the user downloads to another disk or a network folder.
    let converted = video.with_file_name(format!(
        ".yt-dl-compatible-video-{}.mp4",
        std::process::id()
    ));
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
