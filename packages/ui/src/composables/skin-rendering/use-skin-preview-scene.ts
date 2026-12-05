import * as THREE from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { clone as cloneSkeleton } from 'three/examples/jsm/utils/SkeletonUtils.js'
import {
	type ComputedRef,
	markRaw,
	onBeforeMount,
	onUnmounted,
	type Ref,
	ref,
	type ShallowRef,
	shallowRef,
	watch,
} from 'vue'

import {
	applyCapeTexture,
	applyTexture,
	createTransparentTexture,
	loadTexture as loadSkinTexture,
} from '#ui/utils/webgl/skin-rendering.ts'

import type { SkinEarsData, SkinEarsLoader, SkinPreviewBounds, SkinPreviewTuple } from './types'
import { applyEarsMod, isEarsModFeature, removeEarsMod } from './use-ears-mod-features'

const SKIN_LAYER_DEPTH_BIAS = -1

function configureSkinPreviewMesh(mesh: THREE.Mesh) {
	const isSkinLayer = mesh.name.endsWith('_Layer')
	mesh.renderOrder = 0

	const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material]
	materials.forEach((material) => {
		if (!(material instanceof THREE.MeshStandardMaterial) || material.name === 'cape') return

		material.transparent = isSkinLayer
		material.alphaTest = 0.1
		material.depthTest = true
		material.depthWrite = true
		material.polygonOffset = isSkinLayer
		material.polygonOffsetFactor = isSkinLayer ? SKIN_LAYER_DEPTH_BIAS : 0
		material.polygonOffsetUnits = isSkinLayer ? SKIN_LAYER_DEPTH_BIAS : 0
		material.needsUpdate = true
	})
}

function cloneSceneForRenderer(source: THREE.Object3D) {
	const cloned = cloneSkeleton(source)

	cloned.traverse((object) => {
		const mesh = object as THREE.Mesh
		if (!mesh.isMesh || !mesh.material) return

		mesh.material = Array.isArray(mesh.material)
			? mesh.material.map((material) => material.clone())
			: mesh.material.clone()

		configureSkinPreviewMesh(mesh)
	})

	return markRaw(cloned)
}

function disposeScene(root: THREE.Object3D | null) {
	if (!root) return

	const resources = new Set<THREE.BufferGeometry | THREE.Material>()

	root.traverse((object) => {
		const mesh = object as THREE.Mesh
		if (!mesh.isMesh) return

		if (mesh.geometry) resources.add(mesh.geometry)
		if (!mesh.material) return

		const meshMaterials = Array.isArray(mesh.material) ? mesh.material : [mesh.material]
		meshMaterials.forEach((material) => resources.add(material))
	})

	resources.forEach((resource) => resource.dispose())
}

function getMappedTextures(root: THREE.Object3D | null) {
	const textures = new Set<THREE.Texture>()

	root?.traverse((object) => {
		const mesh = object as THREE.Mesh
		if (!mesh.isMesh || !mesh.material) return

		const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material]
		materials.forEach((material) => {
			const map = (material as THREE.MeshStandardMaterial).map
			if (map) textures.add(map)
		})
	})

	return textures
}

function getVisibleMeshBox(
	root: THREE.Object3D,
	includeMesh: (mesh: THREE.Mesh) => boolean = () => true,
): THREE.Box3 | null {
	root.updateWorldMatrix(true, true)

	const result = new THREE.Box3()
	const meshBox = new THREE.Box3()
	const rootParentInverse = new THREE.Matrix4()
	const meshToRootParent = new THREE.Matrix4()
	let found = false

	if (root.parent) {
		rootParentInverse.copy(root.parent.matrixWorld).invert()
	}

	root.traverse((object) => {
		const mesh = object as THREE.Mesh
		if (!mesh.isMesh || !mesh.geometry || mesh.visible === false || !includeMesh(mesh)) return

		const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material]
		if (materials.length && materials.every((material) => material.visible === false)) return

		if (!mesh.geometry.boundingBox) {
			mesh.geometry.computeBoundingBox()
		}

		if (!mesh.geometry.boundingBox) return

		meshToRootParent.multiplyMatrices(rootParentInverse, mesh.matrixWorld)
		meshBox.copy(mesh.geometry.boundingBox).applyMatrix4(meshToRootParent)
		result.union(meshBox)
		found = true
	})

	return found && !result.isEmpty() ? result.clone() : null
}

function isPlayerMesh(mesh: THREE.Mesh) {
	if (isEarsModFeature(mesh)) return false

	const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material]
	return materials.some((material) => material.name !== 'cape')
}

type MaybeReadonlyRef<T> = Ref<T> | ComputedRef<T>

export function useSkinPreviewScene({
	selectedModelSrc,
	textureSrc,
	earsTextureSrc,
	earsLoader,
	slim,
	capeSrc,
	earsEnabled,
	initializeAnimations,
	cleanupAnimationState,
}: {
	selectedModelSrc: MaybeReadonlyRef<string>
	textureSrc: MaybeReadonlyRef<string>
	earsTextureSrc: MaybeReadonlyRef<string | undefined>
	earsLoader: MaybeReadonlyRef<SkinEarsLoader | undefined>
	slim: MaybeReadonlyRef<boolean>
	capeSrc: MaybeReadonlyRef<string | undefined>
	earsEnabled: MaybeReadonlyRef<boolean>
	initializeAnimations: (loadedScene: THREE.Object3D, clips: THREE.AnimationClip[]) => void
	cleanupAnimationState: (root: THREE.Object3D | null) => void
}) {
	const scene = shallowRef<THREE.Object3D | null>(null)
	const lastCapeSrc = ref<string | undefined>(undefined)
	const loadedModelSrc = ref<string | undefined>(undefined)
	const loadedTextureSrc = ref<string | undefined>(undefined)
	const loadedEarsKey = ref<string | undefined>(undefined)
	const loadedCapeSrc = ref<string | undefined>(undefined)
	const texture = shallowRef<THREE.Texture | null>(null)
	const earsData = shallowRef<SkinEarsData | null>(null)
	const capeTexture = shallowRef<THREE.Texture | null>(null)
	const transparentTexture = createTransparentTexture()
	const retiredTextures = new Set<THREE.Texture>()
	const modelCenter = ref<SkinPreviewTuple>([0, 1, 0])
	const modelSize = ref<SkinPreviewTuple>([1, 2, 1])
	const visibleBounds = ref<SkinPreviewBounds>({
		min: [-0.5, 0, -0.5],
		max: [0.5, 2, 0.5],
	})
	const isModelLoaded = ref(false)
	const isTextureLoaded = ref(false)
	const hasEarsFeatures = ref(false)
	let modelLoadVersion = 0
	let textureLoadVersion = 0
	let earsTextureLoadVersion = 0
	let capeLoadVersion = 0
	let isUnmounted = false

	function applyTextureToLoadedModel() {
		if (
			!scene.value ||
			!texture.value ||
			loadedModelSrc.value !== selectedModelSrc.value ||
			loadedTextureSrc.value !== textureSrc.value
		) {
			return
		}

		applyTexture(scene.value, texture.value)
		const ears = loadedEarsKey.value === getEarsKey() ? earsData.value : null
		hasEarsFeatures.value = ears !== null
		if (ears && earsEnabled.value) {
			applyEarsMod(scene.value, ears)
		} else {
			removeEarsMod(scene.value)
		}
	}

	function getEarsKey() {
		const src = earsTextureSrc.value
		return src && earsLoader.value ? `${slim.value}:${src}` : undefined
	}

	function applyCapeTextureToLoadedModel() {
		if (!scene.value || loadedModelSrc.value !== selectedModelSrc.value) return

		applyCapeTexture(
			scene.value,
			loadedCapeSrc.value === capeSrc.value ? capeTexture.value : null,
			transparentTexture,
		)
	}

	async function loadModel(src: string) {
		const loadVersion = ++modelLoadVersion

		try {
			isModelLoaded.value = false
			// The CEF asset handler currently falls back to index.html for .gltf requests.
			// Parse the bundled model directly so the interactive preview does not depend
			// on fetching the model (or its placeholder textures) at runtime.
			const model = JSON.parse(src) as {
				images?: unknown[]
				textures?: unknown[]
				materials?: Array<{
					pbrMetallicRoughness?: { baseColorTexture?: unknown }
				}>
			}
			delete model.images
			delete model.textures
			for (const material of model.materials ?? []) {
				if (material.pbrMetallicRoughness) {
					delete material.pbrMetallicRoughness.baseColorTexture
				}
			}
			const { scene: loadedScene, animations } = await new GLTFLoader().parseAsync(
				JSON.stringify(model),
				'',
			)
			const clonedScene = cloneSceneForRenderer(loadedScene)
			if (isUnmounted || loadVersion !== modelLoadVersion) {
				disposeScene(clonedScene)
				return
			}

			const previousScene = scene.value
			cleanupAnimationState(previousScene)
			removeEarsMod(previousScene)
			disposeScene(previousScene)
			scene.value = clonedScene
			loadedModelSrc.value = src

			applyTextureToLoadedModel()

			applyCapeTextureToLoadedModel()
			disposeRetiredTextures()

			if (animations && animations.length > 0) {
				initializeAnimations(clonedScene, animations)
			}

			updateModelInfo()
			isModelLoaded.value = true
		} catch (error) {
			console.error('Failed to load model:', error)
			if (!isUnmounted && loadVersion === modelLoadVersion) {
				isModelLoaded.value = false
			}
		}
	}

	async function loadAndApplyTexture(src: string) {
		if (!src) return null

		try {
			const loadedTexture = await loadSkinTexture(src)
			if (isUnmounted) {
				loadedTexture.dispose()
				return null
			}
			return loadedTexture
		} catch (error) {
			console.error('Failed to load texture:', error)
			return null
		}
	}

	function replaceTexture(
		slot: ShallowRef<THREE.Texture | null>,
		nextTexture: THREE.Texture | null,
	) {
		if (slot.value) retiredTextures.add(slot.value)
		slot.value = nextTexture
	}

	function disposeRetiredTextures() {
		if (retiredTextures.size === 0) return

		const mappedTextures = getMappedTextures(scene.value)
		retiredTextures.forEach((retiredTexture) => {
			if (mappedTextures.has(retiredTexture)) return

			retiredTexture.dispose()
			retiredTextures.delete(retiredTexture)
		})
	}

	async function loadAndApplyCapeTexture(src: string | undefined) {
		if (src === lastCapeSrc.value) return

		const loadVersion = ++capeLoadVersion
		lastCapeSrc.value = src

		let loadedCapeTexture: THREE.Texture | null = null
		if (src) {
			loadedCapeTexture = await loadAndApplyTexture(src)
		}
		if (isUnmounted || loadVersion !== capeLoadVersion) {
			loadedCapeTexture?.dispose()
			return
		}

		replaceTexture(capeTexture, loadedCapeTexture)
		loadedCapeSrc.value = src
		applyCapeTextureToLoadedModel()
		disposeRetiredTextures()
		updateModelInfo()
	}

	async function loadAndApplyEars() {
		const loadVersion = ++earsTextureLoadVersion
		hasEarsFeatures.value = false

		const key = getEarsKey()
		const src = earsTextureSrc.value
		const load = earsLoader.value
		let loadedEars: SkinEarsData | null = null
		if (key && src && load) {
			try {
				loadedEars = await load(src, slim.value)
			} catch (error) {
				console.error('Failed to load Ears features:', error)
			}
		}
		if (isUnmounted || loadVersion !== earsTextureLoadVersion) return

		earsData.value = loadedEars
		loadedEarsKey.value = key
		applyTextureToLoadedModel()
		updateModelInfo()
	}

	function updateModelInfo() {
		const box = scene.value ? getVisibleMeshBox(scene.value) : null
		const playerBox = scene.value ? getVisibleMeshBox(scene.value, isPlayerMesh) : null

		if (!box) {
			modelCenter.value = [0, 1, 0]
			modelSize.value = [1, 2, 1]
			visibleBounds.value = {
				min: [-0.5, 0, -0.5],
				max: [0.5, 2, 0.5],
			}
			return
		}

		const center = new THREE.Vector3()
		const playerCenter = new THREE.Vector3()
		const rotationCenterBox = playerBox ?? box

		box.getCenter(center)
		rotationCenterBox.getCenter(playerCenter)

		const halfWidth = Math.max(
			Math.abs(box.min.x - playerCenter.x),
			Math.abs(box.max.x - playerCenter.x),
		)
		const halfDepth = Math.max(
			Math.abs(box.min.z - playerCenter.z),
			Math.abs(box.max.z - playerCenter.z),
		)

		modelCenter.value = [playerCenter.x, center.y, playerCenter.z]
		modelSize.value = [
			Math.max(halfWidth * 2, 0.001),
			Math.max(box.max.y - box.min.y, 0.001),
			Math.max(halfDepth * 2, 0.001),
		]
		visibleBounds.value = {
			min: [box.min.x, box.min.y, box.min.z],
			max: [box.max.x, box.max.y, box.max.z],
		}
	}

	watch(
		() => selectedModelSrc.value,
		(src) => loadModel(src),
	)
	watch(
		() => textureSrc.value,
		async (newSrc) => {
			const loadVersion = ++textureLoadVersion

			isTextureLoaded.value = false
			hasEarsFeatures.value = false
			const loadedTexture = await loadAndApplyTexture(newSrc)
			if (isUnmounted || loadVersion !== textureLoadVersion) {
				loadedTexture?.dispose()
				return
			}

			replaceTexture(texture, loadedTexture)
			loadedTextureSrc.value = newSrc
			applyTextureToLoadedModel()
			disposeRetiredTextures()
			updateModelInfo()
			isTextureLoaded.value = true
		},
	)
	watch([() => earsTextureSrc.value, () => earsLoader.value, () => slim.value], loadAndApplyEars)
	watch(
		() => earsEnabled.value,
		() => {
			applyTextureToLoadedModel()
			updateModelInfo()
		},
	)
	watch(
		() => capeSrc.value,
		async (newCapeSrc) => {
			await loadAndApplyCapeTexture(newCapeSrc)
		},
	)

	onBeforeMount(async () => {
		try {
			isTextureLoaded.value = false
			replaceTexture(texture, await loadAndApplyTexture(textureSrc.value))
			loadedTextureSrc.value = textureSrc.value
			isTextureLoaded.value = true

			await loadAndApplyEars()
			await loadModel(selectedModelSrc.value)

			if (capeSrc.value) {
				await loadAndApplyCapeTexture(capeSrc.value)
			}
		} catch (error) {
			console.error('Failed to initialize skin preview:', error)
		}
	})

	onUnmounted(() => {
		isUnmounted = true
		modelLoadVersion++
		textureLoadVersion++
		earsTextureLoadVersion++
		capeLoadVersion++

		cleanupAnimationState(scene.value)
		removeEarsMod(scene.value)
		disposeScene(scene.value)
		scene.value = null
		transparentTexture.dispose()
		replaceTexture(texture, null)
		replaceTexture(capeTexture, null)
		disposeRetiredTextures()
	})

	return {
		hasEarsFeatures,
		isModelLoaded,
		isTextureLoaded,
		modelCenter,
		modelSize,
		scene,
		visibleBounds,
	}
}
