<template>
	<svg class="lg-svg-defs" width="0" height="0" aria-hidden="true" focusable="false">
		<defs>
			<filter
				id="lg-edge-lens"
				x="-5%"
				y="-5%"
				width="110%"
				height="110%"
				color-interpolation-filters="sRGB"
			>
				<feTurbulence
					type="fractalNoise"
					baseFrequency="0.014 0.014"
					numOctaves="2"
					seed="7"
					result="noise"
				/>
				<feGaussianBlur in="noise" stdDeviation="2" result="softNoise" />
				<feDisplacementMap
					in="SourceGraphic"
					in2="softNoise"
					scale="2.5"
					xChannelSelector="R"
					yChannelSelector="G"
				/>
			</filter>
		</defs>
	</svg>
</template>

<style scoped>
.lg-svg-defs {
	position: fixed;
	pointer-events: none;
	opacity: 0;
}
</style>
