export interface LiquidGlassDisplacementMaps {
	pill: string
	panel: string
}

export const REDUCED_REFRACTION_MEDIA_QUERIES = [
	'(prefers-reduced-transparency: reduce)',
	'(prefers-contrast: more)',
	'(prefers-reduced-motion: reduce)',
] as const

const REFRACTIVE_INDEX_GLASS = 1.52

let cachedMaps: LiquidGlassDisplacementMaps | null = null

function clamp(value: number, min: number, max: number): number {
	return Math.min(max, Math.max(min, value))
}

function smoothstep(edge0: number, edge1: number, x: number): number {
	const t = clamp((x - edge0) / (edge1 - edge0), 0, 1)
	return t * t * (3 - 2 * t)
}

/**
 * Signed distance field for a centered rounded rectangle.
 * Negative inside the shape, zero on the perimeter, positive outside.
 */
function roundedRectSdf(
	x: number,
	y: number,
	halfWidth: number,
	halfHeight: number,
	radius: number,
): number {
	const r = Math.min(radius, halfWidth, halfHeight)
	const qx = Math.abs(x) - (halfWidth - r)
	const qy = Math.abs(y) - (halfHeight - r)
	const outside = Math.hypot(Math.max(qx, 0), Math.max(qy, 0))
	const inside = Math.min(Math.max(qx, qy), 0)
	return outside + inside - r
}

/**
 * Physical deflection magnitude at normalized bezel depth `u in (0, 1]` using a
 * convex squircle surface profile and Snell's Law (air n=1.0 -> glass n=1.52).
 */
function convexSquircleDeflection(u: number): number {
	if (u <= 0 || u >= 1) return 0
	const oneMinusU = 1 - u
	const core = Math.max(1e-6, 1 - oneMinusU ** 4)
	const height = core ** 0.25
	const slope = oneMinusU ** 3 / core ** 0.75
	const thetaI = Math.atan(slope)
	const thetaT = Math.asin(clamp(Math.sin(thetaI) / REFRACTIVE_INDEX_GLASS, -1, 1))
	const innerTaper = 1 - smoothstep(0.72, 1.0, u)
	return Math.tan(thetaI - thetaT) * height * innerTaper
}

function computeMaxDeflection(): number {
	let peak = 1e-4
	for (let i = 1; i < 200; i++) {
		const u = i / 200
		const d = convexSquircleDeflection(u)
		if (d > peak) peak = d
	}
	return peak
}

/**
 * Generates an sRGB PNG displacement map where the interior is exact neutral
 * rgb(128, 128, 128) for 0% text/content distortion and the perimeter bezel encodes
 * smooth inward refraction vectors.
 */
function createBezelDisplacementDataUri(
	width: number,
	height: number,
	radius: number,
	bezelPx: number,
): string {
	const canvas = document.createElement('canvas')
	canvas.width = width
	canvas.height = height
	const ctx = canvas.getContext('2d')
	if (!ctx) return ''

	const imageData = ctx.createImageData(width, height)
	const data = imageData.data
	const halfW = width / 2
	const halfH = height / 2
	const maxDeflection = computeMaxDeflection()

	for (let py = 0; py < height; py++) {
		const cy = py + 0.5 - halfH
		for (let px = 0; px < width; px++) {
			const cx = px + 0.5 - halfW
			const offset = (py * width + px) * 4
			const sdf = roundedRectSdf(cx, cy, halfW, halfH, radius)
			const distFromEdge = -sdf

			if (distFromEdge <= 0 || distFromEdge >= bezelPx) {
				data[offset] = 128
				data[offset + 1] = 128
				data[offset + 2] = 128
				data[offset + 3] = 255
				continue
			}

			const u = clamp(distFromEdge / bezelPx, 0, 1)
			const mag = clamp(convexSquircleDeflection(u) / maxDeflection, 0, 1)

			// Negated SDF gradient points strictly inward toward the lens interior.
			const gx =
				roundedRectSdf(cx + 0.5, cy, halfW, halfH, radius) -
				roundedRectSdf(cx - 0.5, cy, halfW, halfH, radius)
			const gy =
				roundedRectSdf(cx, cy + 0.5, halfW, halfH, radius) -
				roundedRectSdf(cx, cy - 0.5, halfW, halfH, radius)
			const len = Math.hypot(gx, gy) || 1
			const nx = -gx / len
			const ny = -gy / len

			data[offset] = clamp(Math.round(128 + nx * mag * 127), 0, 255)
			data[offset + 1] = clamp(Math.round(128 + ny * mag * 127), 0, 255)
			data[offset + 2] = 128
			data[offset + 3] = 255
		}
	}

	ctx.putImageData(imageData, 0, 0)
	return canvas.toDataURL('image/png')
}

export function isChromiumWebView(): boolean {
	if (typeof navigator === 'undefined') {
		return false
	}

	// Only Chromium / Edge WebView2 reliably evaluates SVG feDisplacementMap in backdrop-filter.
	return /Chrome\/|Edg\//.test(navigator.userAgent)
}

export function supportsBackdropUrlDisplacement(): boolean {
	if (typeof window === 'undefined' || typeof CSS === 'undefined' || !isChromiumWebView()) {
		return false
	}

	if (!CSS.supports('backdrop-filter', 'blur(4px) url(#lg-refract-pill)')) {
		return false
	}

	return !REDUCED_REFRACTION_MEDIA_QUERIES.some((query) => window.matchMedia(query).matches)
}

export function getLiquidGlassDisplacementMaps(): LiquidGlassDisplacementMaps | null {
	if (typeof document === 'undefined') return null
	if (cachedMaps) return cachedMaps

	const pill = createBezelDisplacementDataUri(160, 48, 24, 9)
	const panel = createBezelDisplacementDataUri(192, 128, 20, 12)
	if (!pill || !panel) return null

	cachedMaps = { pill, panel }
	return cachedMaps
}
