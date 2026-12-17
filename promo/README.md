# BuildLens 竖屏短片

成片为 1080 × 1920、30 帧/秒、30 秒，采用 H.264 和 AAC 立体声。六段画面各五秒，依次展示长命令、精简阶段、错误上下文、详细模式、多语言和本地包安装。中文标题直接嵌入画面。音乐与按键音由 `sound.py` 合成，未使用外部歌曲或配音。终端画面根据构建样例重新排版，便于在手机上阅读。

## 重新制作

需要 Chrome 或 Chromium、Node.js、Python 3、FFmpeg、Noto Sans CJK SC 和等宽字体。在仓库根目录运行下列命令。也可以使用已经安装的 `visual-explainer-video`，跳过 npx 的临时安装。预览时先检查每张静帧的换行。

```sh
mkdir -p dist
npx -y -p visual-explainer -p playwright-core visual-explainer-video promo/buildlens.html --stills
npx -y -p visual-explainer -p playwright-core visual-explainer-video promo/buildlens.html "$PWD/dist/master.mp4" --fps 30
promo/encode.sh "$PWD/dist/master.mp4" "$PWD/dist/BuildLens-30s.mp4"
ffprobe -v error -show_entries stream=codec_name,width,height,r_frame_rate,duration,nb_frames dist/BuildLens-30s.mp4
```

网页把竖屏画布逆时针旋转后放入横向渲染器。母片横置是预期行为。编码脚本会顺时针转回、调整响度并写入正式 MP4。重新导出时请使用新的文件名，以免覆盖已有成片。
