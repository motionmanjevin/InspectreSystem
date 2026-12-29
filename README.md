# InSpectre

InSpectre watches cameras the operator owns and turns the live picture into specific events: door crossings, counter dwell, waiting-area dwell, crowd buildup, sudden close contact, and camera health. It does not keep a second continuous recording. When an event needs footage, it asks the existing recorder for that time window.

This build is the appliance software. A later image can boot a stripped Linux base whose only job is InSpectre. Face identification is out of scope.

## What runs where

- `engine/` is the Rust analysis service. It decodes the sample entrance clip or an RTSP camera, runs one detector pass, tracks people, and stores event metadata in SQLite.
- `web/` is the operator console. It expects the engine on the same machine.
- The sample recorder is the entrance clip. Clip requests cut a short window with ffmpeg. A real recorder can be reached with `INSPECTRE_NVR_TEMPLATE`, using `{start}`, `{end}`, and `{duration}`.

## Requirements

- Rust 1.92 or newer
- Node.js 20 or newer
- ffmpeg on `PATH`
- About 1 GB of free disk for the detector models, build files, and dependencies

Setup installs any of those tools that are missing. The sample clip and the ONNX models are not stored in git. Setup downloads the models. If `nn.mp4` or `entrance.mp4` is on the Desktop or in Downloads, setup copies it to `media/entrance.mp4`.

## Run on your computer

macOS or Linux:

```bash
git clone https://github.com/motionmanjevin/InspectreSystem.git
cd InspectreSystem
chmod +x scripts/*.sh
scripts/setup.sh
```

Copy the sample clip into `media/entrance.mp4`, then start two terminals:

```bash
scripts/run-engine.sh
scripts/run-console.sh
```

Windows PowerShell:

```powershell
git clone https://github.com/motionmanjevin/InspectreSystem.git
cd InspectreSystem
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
```

Copy the sample clip into `media\entrance.mp4`, then start two terminals:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\run-engine.ps1
powershell -ExecutionPolicy Bypass -File scripts\run-console.ps1
```

Open [http://127.0.0.1:18766](http://127.0.0.1:18766). The engine listens on `127.0.0.1:18765`.

The first engine start compiles a release build and can take several minutes. Later starts are faster.

## Configuration

Setup copies `.env.example` to `.env` if `.env` is missing. The engine reads that file from the repository root. Values already set in the shell win.

Set `INSPECTRE_SOURCE` to an `rtsp://` URL to watch a live camera. Keep `media/entrance.mp4` as the sample archive for clip windows, or set `INSPECTRE_NVR_TEMPLATE` for the site recorder.

Optional Qwen review reads `QWEN_API_KEY`, `QWEN_BASE_URL`, and `QWEN_VL_PLUS_MODEL`. Without the key, local alerts still run. Do not commit `.env`. A review sends a few frames from the event window, not the live stream.

## Models

Candidates were run on the entrance footage with two CPU threads. D-FINE counts below use a 0.50 score cutoff; the appliance runs D-FINE at 0.53. Times are median inference on the build host, not a Pi 5 measurement.

| Model | License | t010 people | t040 overhead | t400 crowd | Median ms |
| --- | --- | ---: | ---: | ---: | ---: |
| D-FINE-S crowd | Apache-2.0 | 8 | 5 | 13 | 193 |
| YOLOX-s | Apache-2.0 | 4 | 0 | 10 | 91 |
| YOLOX-tiny | Apache-2.0 | 5 | 0 | 9 | 25 |
| YOLOX-nano | Apache-2.0 | 2 | 0 | 9 | 7 |
| YOLO11n | AGPL-3.0 | 3 | 0 | 8 | 35 |

D-FINE is the detector on every profile, with the score threshold at 0.53. It is the only tested model that still found people on the overhead foreground view. The engine analyzes 1280x720 on the dev and mini PC profiles, and 960x540 on the Pi profiles. At the smaller size, distant diners are easier to miss, and a table can still be boxed. Crowd counts are estimates.

YOLOX-tiny is faster and is available with `INSPECTRE_DETECTOR=yolox`. On this camera it missed the overhead views that the counter and waiting rules need. YOLO11n was not shipped because its weights are AGPL-3.0.

Hailo inference is not available in this environment. The `pi5-hailo` profile reports that the accelerator is absent and stays on the CPU path.

## Profiles

Set `INSPECTRE_PROFILE` to `dev`, `pi5-cpu`, `pi5-4g`, `pi5-8g`, `pi5-hailo`, or `mini-pc`.

- `dev` analyzes 4 frames per second.
- `mini-pc` analyzes 2 frames per second.
- Pi profiles analyze 1 frame per second, because D-FINE is the detector that can see this camera.
