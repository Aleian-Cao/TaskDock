export interface ResizedImage {
  dataUrl: string;
  width: number;
  height: number;
  sizeKb: number;
}

const DEFAULT_MAX_WIDTH = 1280;
const DEFAULT_QUALITY = 0.85;
const DEFAULT_MAX_BYTES = 2 * 1024 * 1024;

function estimateDataUrlBytes(dataUrl: string): number {
  const commaIdx = dataUrl.indexOf(',');
  const base64 = commaIdx >= 0 ? dataUrl.slice(commaIdx + 1) : dataUrl;
  const padding = base64.endsWith('==') ? 2 : base64.endsWith('=') ? 1 : 0;
  return Math.max(0, Math.floor((base64.length * 3) / 4) - padding);
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error('Failed to decode image file'));
    img.src = src;
  });
}

function drawToJpeg(
  img: HTMLImageElement,
  width: number,
  height: number,
  quality: number
): string {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d');
  if (!ctx) {
    throw new Error('Canvas 2D context is unavailable');
  }
  // Fill opaque white before painting so transparent PNG screenshots convert cleanly to JPEG.
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, width, height);
  ctx.drawImage(img, 0, 0, width, height);
  return canvas.toDataURL('image/jpeg', quality);
}

/**
 * Resize an uploaded or clipboard-pasted image client-side to <= 1280px wide JPEG (~0.85 quality, <= 2 MB target).
 */
export async function resizeImageToJpeg(
  file: Blob,
  maxWidth = DEFAULT_MAX_WIDTH,
  quality = DEFAULT_QUALITY,
  maxBytes = DEFAULT_MAX_BYTES
): Promise<ResizedImage> {
  const objectUrl = URL.createObjectURL(file);
  try {
    const img = await loadImage(objectUrl);
    const naturalW = img.naturalWidth || img.width || 1;
    const naturalH = img.naturalHeight || img.height || 1;

    let targetW = naturalW;
    let targetH = naturalH;
    if (naturalW > maxWidth) {
      targetW = maxWidth;
      targetH = Math.max(1, Math.round((naturalH * maxWidth) / naturalW));
    }

    let currentQuality = quality;
    let dataUrl = drawToJpeg(img, targetW, targetH, currentQuality);
    let bytes = estimateDataUrlBytes(dataUrl);

    const qualitySteps = [0.75, 0.65, 0.55];
    for (const q of qualitySteps) {
      if (bytes <= maxBytes) break;
      if (q < currentQuality) {
        currentQuality = q;
        dataUrl = drawToJpeg(img, targetW, targetH, currentQuality);
        bytes = estimateDataUrlBytes(dataUrl);
      }
    }

    let downscaleAttempts = 0;
    while (bytes > maxBytes && targetW > 480 && downscaleAttempts < 3) {
      targetW = Math.max(480, Math.round(targetW * 0.8));
      targetH = Math.max(1, Math.round((naturalH * targetW) / naturalW));
      dataUrl = drawToJpeg(img, targetW, targetH, currentQuality);
      bytes = estimateDataUrlBytes(dataUrl);
      downscaleAttempts += 1;
    }

    return {
      dataUrl,
      width: targetW,
      height: targetH,
      sizeKb: Math.max(1, Math.round(bytes / 1024)),
    };
  } finally {
    URL.revokeObjectURL(objectUrl);
  }
}
