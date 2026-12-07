import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { existsSync, readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  animatedTranslation,
  attributedTriangle,
  basisTexturedGlb,
  embeddedTriangle,
  emissiveTransformQuad,
  externalTriangle,
  multiUvEmissiveQuad,
  normalMappedQuad,
  solidColorPng,
  tinySplatGltf,
  tinySplatPly,
  triangleBytes,
  vertexColoredTriangle,
} from './smoke-fixtures.ts';
import { decodeFirstDracoPrimitive } from './draco-interop.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..', '..');

// See fbx-test-utils.ts for why this reads web/.env: an external fixture
// checkout is local by nature, and does not belong in source.
try {
  process.loadEnvFile(path.resolve(here, '..', '.env'));
} catch {
  // No web/.env: the fixture-gated cases below skip themselves.
}

const mixamoFixtureRoot = process.env.FBX_FIXTURES
  || path.resolve(repoRoot, 'testdata', 'external', 'fbx');
const mixamoFbx = process.env.MIXAMO_FBX || path.resolve(mixamoFixtureRoot, 'mixamo.fbx');
const sambaFbx = process.env.SAMBA_FBX || path.resolve(mixamoFixtureRoot, 'Samba Dancing.fbx');

async function waitForConverterReady(page: Page) {
  await expect(page.locator('#console')).toContainText('Ready to convert 3D files!');
}

// Test-only globals stashed on `window` inside page.evaluate/addInitScript
// closures further below, to observe what the WebGL2 monkeypatches there
// captured. These never exist outside this spec's own instrumentation.
declare global {
  interface Window {
    __textureUploads: {
      compressed: Array<{ level: number; format: number; width: number; height: number; bytes: number }>;
      plain: number;
    };
    __frameSamples: number[][];
    __frameOriginals: Record<string, (...args: any[]) => any>;
  }
}

test('glTF asset API reads document, geometry, accessors, GLB, and resources', async ({ page }) => {
  await page.goto('/index.html');
  const result = await page.evaluate(async ({ animated, embedded, external, resource }) => {
    const api = await import('/pkg/gltf.js' as string);
    await api.default();

    const data = new TextEncoder().encode(embedded);
    const asset = new api.GltfAsset(data, '2.0');
    const packed = asset.readPrimitive(0, 0);
    const accessor = asset.readAccessor(0);
    const bufferView = asset.bufferViewBytes(0);
    const sceneDocument = JSON.parse(new TextDecoder().decode(asset.json()));
    const glb = asset.glb(2);
    const roundtrip = new api.GltfAsset(glb, '2.0');
    let missing = false;
    try {
      new api.GltfAsset(new TextEncoder().encode(external), '2.0');
    } catch (error) {
      missing = String(error).includes('missing.bin');
    }
    const resolved = api.GltfAsset.withResources(
      new TextEncoder().encode(external),
      { 'missing.bin': new Uint8Array(resource) },
      '2.0',
    );
    const animatedAsset = new api.GltfAsset(new TextEncoder().encode(animated), '2.0');
    const times = animatedAsset.readAccessor(0);
    const translations = animatedAsset.readAccessor(1);
    return {
      document: asset.summary(),
      geometry: { meshes: asset.meshCount(), bytes: packed.attributeBytes(0).length },
      accessor: {
        count: accessor.count(),
        type: accessor.accessorType(),
        components: accessor.components(),
        componentType: accessor.componentType(),
        normalized: accessor.normalized(),
        bytes: accessor.bytes().length,
      },
      bufferViewBytes: bufferView.length,
      sceneDocument: {
        roots: sceneDocument.scenes[sceneDocument.scene ?? 0]?.nodes ?? [],
        meshes: sceneDocument.meshes?.length ?? 0,
        materials: sceneDocument.materials?.length ?? 0,
      },
      animation: {
        times: Array.from(new Float32Array(times.bytes().buffer)),
        translations: Array.from(new Float32Array(translations.bytes().buffer)),
        outputType: translations.accessorType(),
        outputBufferViewBytes: animatedAsset.bufferViewBytes(1).length,
      },
      roundtrip: roundtrip.summary(),
      missing,
      resolved: resolved.summary(),
    };
  }, {
    animated: animatedTranslation(),
    embedded: embeddedTriangle(),
    external: externalTriangle(),
    resource: Array.from(triangleBytes()),
  });

  expect(result.document.success).toBe(true);
  expect(result.document.meshCount).toBe(1);
  expect(result.geometry).toEqual({ meshes: 1, bytes: 36 });
  expect(result.accessor).toEqual({
    count: 3,
    type: 'VEC3',
    components: 3,
    componentType: 5126,
    normalized: false,
    bytes: 36,
  });
  expect(result.bufferViewBytes).toBe(36);
  expect(result.sceneDocument).toEqual({ roots: [0], meshes: 1, materials: 0 });
  expect(result.animation).toEqual({
    times: [0, 1],
    translations: [0, 0, 0, 1, 2, 3],
    outputType: 'VEC3',
    outputBufferViewBytes: 24,
  });
  expect(result.roundtrip.success).toBe(true);
  expect(result.missing).toBe(true);
  expect(result.resolved.success).toBe(true);
});

test('glTF can build a portable SceneDocument without browser image handles', async ({ page }) => {
  await page.goto('/index.html');
  const result = await page.evaluate(async ({ animated }) => {
    const [api, sceneDocument, viewerAdapter] = await Promise.all([
      import('/pkg/gltf.js' as string),
      import('/gltf-scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);
    await api.default();
    const document = sceneDocument.buildSceneDocumentFromGltf(
      new TextEncoder().encode(animated), {}, api,
    );
    const scene = viewerAdapter.buildViewerSceneFromDocument(document);
    return {
      nodes: document.nodes.length,
      accessors: document.accessors.length,
      clips: scene.animations.length,
      firstPath: scene.animations[0]?.channels[0]?.path,
      textureHasImage: Object.hasOwn(scene.textures[0] || {}, 'image'),
    };
  }, { animated: animatedTranslation() });

  expect(result.nodes).toBeGreaterThan(0);
  expect(result.accessors).toBeGreaterThan(0);
  expect(result.clips).toBe(1);
  expect(result.firstPath).toBe('translation');
  expect(result.textureHasImage).toBe(false);
});

test('portable SceneDocument serializes through typed glTF WASM to GLB', async ({ page }) => {
  await page.goto('/index.html');
  const result = await page.evaluate(async ({ animated }) => {
    const [api, importer, exporter] = await Promise.all([
      import('/pkg/gltf.js' as string),
      import('/gltf-scene-document.js' as string),
      import('/scene-document-gltf.js' as string),
    ]);
    await api.default();
    const document = importer.buildSceneDocumentFromGltf(
      new TextEncoder().encode(animated), {}, api,
    );
    const output = exporter.serializeSceneDocumentToGlb(document, api);
    const roundtrip = new api.GltfAsset(output.binary, '2.0');
    const summary = roundtrip.summary();
    roundtrip.free();
    return {
      magic: Array.from(output.binary.slice(0, 4)),
      summary,
      warnings: output.warnings.length,
      capabilities: output.capabilities,
    };
  }, { animated: animatedTranslation() });

  expect(result.magic).toEqual([0x67, 0x6c, 0x54, 0x46]);
  expect(result.summary.success).toBe(true);
  expect(result.summary.sceneCount).toBe(1);
  expect(result.capabilities.gltf20).toBe(true);
  expect(result.capabilities.glb).toBe(true);
  expect(result.warnings).toBeGreaterThanOrEqual(0);
});

test('FBX SceneDocument exports to GLB and reloads without flattening', async ({ page }) => {
  test.skip(!existsSync(mixamoFbx) || !existsSync(sambaFbx), 'local Mixamo/Samba FBX fixtures are unavailable');
  await page.goto('/index.html');
  await waitForConverterReady(page);

  for (const fixture of [mixamoFbx, sambaFbx]) {
    await page.locator('#file-input').setInputFiles(fixture);
    await expect(page.locator('#console')).toContainText('Preview ready');
    await expect(page.locator('#scene-summary-compact')).toHaveCount(0);
    await expect(page.locator('#scene-panel')).toBeVisible();
    expect(await page.locator('#scene-panel').evaluate((element) => Boolean(element.closest('#scene-section')))).toBe(true);
    expect(await page.locator('#scene-panel').evaluate((element) => element.tagName)).toBe('SECTION');
    await expect(page.locator('#scene-tree .scene-tree-row')).not.toHaveCount(0);
    await expect(page.locator('#scene-tree .scene-tree-node')).not.toHaveCount(0);
    await expect(page.locator('#scene-node-stat')).not.toHaveText('0');
    await expect(page.locator('#scene-capability-summary')).toContainText('shared scene model');
    await expect(page.locator('#viewer-animation')).toBeVisible();
    await page.locator('[data-choice-for="export-format"] [data-value="glb"]').click();
    const downloadPromise = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    const download = await downloadPromise;
    await expect(page.locator('#console')).toContainText('SceneDocument capabilities:');
    const downloadedPath = await download.path();
    expect(downloadedPath).not.toBeNull();
    const bytes = await readFile(downloadedPath!);
    expect(bytes.subarray(0, 4).toString('binary')).toBe('glTF');
    expect(bytes.length).toBeGreaterThan(20);

    await page.locator('#file-input').setInputFiles({
      name: 'fbx-scene-roundtrip.glb',
      mimeType: 'model/gltf-binary',
      buffer: bytes,
    });
    await expect(page.locator('#console')).toContainText('Successfully parsed fbx-scene-roundtrip.glb');
    await expect(page.locator('#console')).toContainText('Preview ready');
    await expect(page.locator('#console')).not.toContainText('Preview failed');
    await page.locator('#clear-file').click();
    await expect(page.locator('#drop-zone')).toBeVisible();
  }
});

test('FBX SceneDocument exports through the typed FBX writer', async ({ page }) => {
  test.skip(!existsSync(mixamoFbx), 'local Mixamo FBX fixture is unavailable');
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(mixamoFbx);
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#scene-summary-compact')).toHaveCount(0);
  await expect(page.locator('#scene-panel')).toBeVisible();
  expect(await page.locator('#scene-panel').evaluate((element) => Boolean(element.closest('#scene-section')))).toBe(true);
  expect(await page.locator('#export-section').evaluate((element) => Boolean(element.closest('#export-sidebar')))).toBe(true);
  expect(await page.locator('#export-stats').evaluate((element) => Boolean(element.closest('#export-sidebar')))).toBe(true);
  expect(await page.locator('#export-stats').evaluate((element) => element.parentElement?.children[1] === element)).toBe(true);
  // Warnings have a single home, directly under the Export panel.
  await expect(page.locator('#warnings-container')).toHaveCount(0);
  expect(await page.locator('#scene-warnings-section').evaluate((element) => Boolean(element.closest('#export-sidebar')))).toBe(true);
  await page.locator('[data-choice-for="export-format"] [data-value="fbx"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const download = await downloadPromise;
  const downloadedPath = await download.path();
  expect(downloadedPath).not.toBeNull();
  const bytes = await readFile(downloadedPath!);
  expect(bytes.subarray(0, 21).toString('binary')).toBe('Kaydara FBX Binary  \u0000');
  await page.locator('#file-input').setInputFiles({
    name: 'scene-document-roundtrip.fbx',
    mimeType: 'application/octet-stream',
    buffer: bytes,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed scene-document-roundtrip.fbx');
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
});

test('shared scene details expose all animation clips', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fox = path.join(repoRoot, 'testdata', 'Fox', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fox, 'Fox.gltf'),
    path.join(fox, 'Fox.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#scene-panel')).toBeVisible();
  expect(await page.locator('#scene-panel').evaluate((element) => Boolean(element.closest('#scene-section')))).toBe(true);
  await expect(page.locator('#scene-clip-stat')).toHaveText('3');
  await expect(page.locator('#anim-clip option')).toHaveCount(3);
});

test('clicking the animated preview keeps focus on the viewport, not the clip picker', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fox = path.join(repoRoot, 'testdata', 'Fox', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fox, 'Fox.gltf'),
    path.join(fox, 'Fox.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#viewer-animation')).toBeVisible();

  const box = await page.locator('#viewer-canvas').boundingBox();
  await page.mouse.click(box!.x + box!.width * 0.5, box!.y + box!.height * 0.5);
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('viewer-canvas');

  // Opening the picker and closing it with Escape hands focus back to the
  // trigger rather than dropping it on the body.
  await page.locator('#anim-clip-trigger').click();
  await expect(page.locator('#anim-clip-menu')).toBeVisible();

  // The same control as the sidebar's variant picker, on a different surface,
  // and it has to hold the same two things there: the chosen row renders as
  // the field, and the list is the lower half of that control rather than a
  // popup that floated in over the viewport. Both are stated here as well as
  // on the variant picker, because each surface names its own colours and a
  // gate on one of them lets the other drift.
  await page.mouse.move(0, 0);
  await page.waitForTimeout(300);
  const clipPaint = await page.evaluate(() => {
    const rendered = (element: Element | null) => {
      const layers: number[][] = [];
      for (let node: Element | null = element; node; node = node.parentElement) {
        const match = getComputedStyle(node).backgroundColor.match(/rgba?\(([^)]+)\)/);
        if (!match) continue;
        const [red, green, blue, alpha = 1] = match[1].split(',').map(Number.parseFloat);
        if (alpha === 0) continue;
        layers.push([red, green, blue, alpha]);
        if (alpha === 1) break;
      }
      let [red, green, blue] = layers.pop() ?? [0, 0, 0];
      while (layers.length > 0) {
        const [r, g, b, a] = layers.pop()!;
        red = r * a + red * (1 - a);
        green = g * a + green * (1 - a);
        blue = b * a + blue * (1 - a);
      }
      return [red, green, blue].map(Math.round).join(',');
    };
    const menu = document.querySelector('#anim-clip-menu')!;
    return {
      field: rendered(document.querySelector('#anim-clip-trigger')),
      selected: rendered(menu.querySelector('.menu-picker-option.selected')),
      shadow: getComputedStyle(menu).boxShadow,
    };
  });
  expect(clipPaint.selected).toBe(clipPaint.field);
  expect(clipPaint.shadow).toBe('none');

  await page.keyboard.press('Escape');
  await expect(page.locator('#anim-clip-menu')).toBeHidden();
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('anim-clip-trigger');
});

test('Space toggles playback from the viewport but not from a focused control', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fox = path.join(repoRoot, 'testdata', 'Fox', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fox, 'Fox.gltf'),
    path.join(fox, 'Fox.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#viewer-animation')).toBeVisible();

  // The play button label tracks `viewer.animation.playing`.
  const play = page.locator('#anim-play');
  await expect(play).toHaveAttribute('aria-label', 'Pause animation');

  await page.locator('#viewer-canvas').click();
  await page.keyboard.press('Space');
  await expect(play).toHaveAttribute('aria-label', 'Play animation');
  await page.keyboard.press('Space');
  await expect(play).toHaveAttribute('aria-label', 'Pause animation');

  // On the Loop checkbox, Space belongs to the checkbox.
  const loop = page.locator('#anim-loop');
  await loop.focus();
  const checked = await loop.isChecked();
  await page.keyboard.press('Space');
  expect(await loop.isChecked()).toBe(!checked);
  await expect(play).toHaveAttribute('aria-label', 'Pause animation');
});

test('the animation timeline follows playback and holds still when paused', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fox = path.join(repoRoot, 'testdata', 'Fox', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fox, 'Fox.gltf'),
    path.join(fox, 'Fox.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#viewer-animation')).toBeVisible();

  const timeLabel = page.locator('#anim-time');
  const scrub = page.locator('#anim-scrub');
  const readTime = () => timeLabel.textContent();

  // Playing: the label has to move on its own.
  const started = await readTime();
  await expect.poll(readTime).not.toBe(started);

  // Paused: it has to stop, including the scrub position.
  await page.locator('#viewer-canvas').click();
  await page.keyboard.press('Space');
  await expect(page.locator('#anim-play')).toHaveAttribute('aria-label', 'Play animation');
  const paused = await readTime();
  const pausedScrub = await scrub.inputValue();
  await page.waitForTimeout(300);
  expect(await readTime()).toBe(paused);
  expect(await scrub.inputValue()).toBe(pausedScrub);
});

test('scene details stays hidden before load and exposes a hierarchy tree after load', async ({ page }) => {
  await page.goto('/index.html');
  await expect(page.locator('#scene-section')).toBeHidden();
  await expect(page.locator('#scene-warnings-section')).toBeHidden();
  await waitForConverterReady(page);
  const fox = path.join(repoRoot, 'testdata', 'Fox', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fox, 'Fox.gltf'),
    path.join(fox, 'Fox.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#scene-section')).toBeVisible();
  await expect(page.locator('#scene-tree')).toBeVisible();
  await expect(page.locator('#scene-tree .scene-tree-row')).not.toHaveCount(0);
  // The root scene block never collapses, so it is a plain section without an open state.
  await expect(page.locator('#scene-panel')).toBeVisible();
  expect(await page.locator('#scene-panel').evaluate((element) => element.tagName)).toBe('SECTION');
  await expect(page.locator('#scene-tree .scene-tree-node[open]')).not.toHaveCount(0);
  await expect(page.locator('#scene-tree .scene-tree-badge-animation')).not.toHaveCount(0);
  await expect(page.locator('#scene-tree .scene-tree-children')).not.toHaveCount(0);
  await expect(page.locator('#scene-tree .scene-tree-twisty')).not.toHaveCount(0);
  // Branch rows stay obviously expandable: collapse-all then expand-all round-trips.
  await page.locator('#scene-tree-collapse').click();
  await expect(page.locator('#scene-tree .scene-tree-node[open]')).toHaveCount(0);
  await page.locator('#scene-tree-expand').click();
  await expect(page.locator('#scene-tree .scene-tree-node:not([open])')).toHaveCount(0);
  // Warnings live in their own collapsible panel that only appears when there is something to show.
  const warningsVisible = await page.locator('#scene-warnings-section').isVisible();
  if (warningsVisible) {
    expect(await page.locator('#scene-warnings').evaluate((element) => (element as HTMLDetailsElement).open)).toBe(false);
    expect(Number(await page.locator('#scene-warning-count').textContent())).toBeGreaterThan(0);
  }
  const layout = await page.locator('.sidebar').first().evaluate((element) => ({
    overflowY: getComputedStyle(element).overflowY,
    maxHeight: getComputedStyle(element).maxHeight,
  }));
  expect(layout.overflowY).toBe('auto');
  expect(layout.maxHeight).not.toBe('none');
});

test('glTF CUBICSPLINE scales tangents by keyframe duration', async ({ page }) => {
  await page.goto('/index.html');
  const values = await page.evaluate(async () => {
    const { cubicSplineInterpolate } = await import('/viewer.js' as string);
    return {
      twoSeconds: cubicSplineInterpolate(0, 1, 0, 0, 0.5, 2),
      halfSecond: cubicSplineInterpolate(0, 1, 0, 0, 0.5, 0.5),
    };
  });

  expect(values.twoSeconds).toBeCloseTo(0.25);
  expect(values.halfSecond).toBeCloseTo(0.0625);
});

test('preview Reset restores the default orbit camera direction', async ({ page }) => {
  await page.goto('/index.html');
  const camera = await page.evaluate(async () => {
    const { Viewer } = await import('/viewer.js' as string);
    const viewer = Object.create(Viewer.prototype);
    viewer.camera = {
      target: new Float32Array([8, 9, 10]),
      distance: 42,
      azimuth: -1.3,
      elevation: 1.1,
    };
    viewer.scene = {};
    viewer.autoRotate = true;
    viewer._updateWorldMatrices = () => {};
    viewer._updateSceneBounds = () => {};
    viewer._disposeGrid = () => {};
    viewer._fitCameraToScene = () => {
      viewer.camera.target.set([1, 2, 3]);
      viewer.camera.distance = 7;
    };

    viewer.resetView();
    return {
      azimuth: viewer.camera.azimuth,
      elevation: viewer.camera.elevation,
      target: Array.from(viewer.camera.target),
      distance: viewer.camera.distance,
      autoRotate: viewer.autoRotate,
    };
  });

  expect(camera.azimuth).toBeCloseTo(Math.PI * 0.25);
  expect(camera.elevation).toBeCloseTo(Math.PI * 0.09);
  expect(camera.target).toEqual([1, 2, 3]);
  expect(camera.distance).toBe(7);
  expect(camera.autoRotate).toBe(true);
});

test('viewport pan slides inside the camera plane and vertical orbit follows the drag', async ({ page }) => {
  await page.goto('/index.html');
  const state = await page.evaluate(async () => {
    const { Viewer } = await import('/viewer.js' as string);
    const viewer = Object.create(Viewer.prototype);
    viewer.camera = {
      target: new Float32Array([0, 0, 0]),
      distance: 10,
      // Looking down -X: a horizontal drag must move the target along Z.
      azimuth: Math.PI * 0.5,
      elevation: 0,
      fov: Math.PI * 0.5,
    };
    viewer.canvas = { clientHeight: 100, height: 100 };
    viewer._basisRight = new Float32Array(3);
    viewer._basisUp = new Float32Array(3);
    viewer._basisForward = new Float32Array(3);
    viewer._pivotScratch = new Float32Array(3);

    // 2 * distance * tan(fov / 2) / height = 0.2 world units per pixel.
    viewer._panBy(10, 5);
    const panned = Array.from(viewer.camera.target);

    viewer._orbitBy(0.3, 0.1);
    return {
      panned,
      azimuth: viewer.camera.azimuth,
      elevation: viewer.camera.elevation,
    };
  });

  expect(state.panned[0]).toBeCloseTo(0);
  expect(state.panned[1]).toBeCloseTo(1);
  expect(state.panned[2]).toBeCloseTo(2);
  expect(state.azimuth).toBeCloseTo(Math.PI * 0.5 - 0.3);
  expect(state.elevation).toBeCloseTo(0.1);
});

test('viewport orbit turns around the scene centre after the target has moved', async ({ page }) => {
  await page.goto('/index.html');
  const state = await page.evaluate(async () => {
    const { Viewer } = await import('/viewer.js' as string);
    const viewer = Object.create(Viewer.prototype);
    viewer.camera = {
      // Flown 5 units forward, so the look-at point is no longer the model.
      target: new Float32Array([0, 0, -5]),
      distance: 10,
      azimuth: 0,
      elevation: 0,
      fov: Math.PI * 0.5,
    };
    viewer.scene = { aabb: { min: [-1, -1, -1], max: [1, 1, 1] } };
    viewer._basisRight = new Float32Array(3);
    viewer._basisUp = new Float32Array(3);
    viewer._basisForward = new Float32Array(3);
    viewer._pivotScratch = new Float32Array(3);

    viewer._orbitBy(Math.PI * 0.5, 0);
    const eye = Array.from(viewer._cameraPosition(new Float32Array(3)));
    return { target: Array.from(viewer.camera.target), eye };
  });

  // A quarter turn about the origin takes the eye from (0, 0, 5) to (-5, 0, 0)
  // and carries the look-at point with it, so the model stays framed the same.
  expect(state.eye[0]).toBeCloseTo(-5);
  expect(state.eye[1]).toBeCloseTo(0);
  expect(state.eye[2]).toBeCloseTo(0);
  expect(state.target[0]).toBeCloseTo(5);
  expect(state.target[2]).toBeCloseTo(0);
});

test('viewport wheel zoom keeps the point under the cursor and scales its limits to the scene', async ({ page }) => {
  await page.goto('/index.html');
  const state = await page.evaluate(async () => {
    const { Viewer } = await import('/viewer.js' as string);
    const viewer = Object.create(Viewer.prototype);
    viewer.camera = {
      target: new Float32Array([0, 0, 0]),
      distance: 10,
      azimuth: 0,
      elevation: 0,
      fov: Math.PI * 0.5,
      minDistance: 0.05,
      maxDistance: 1000,
    };
    viewer.canvas = {
      clientHeight: 100,
      height: 100,
      getBoundingClientRect: () => ({ left: 0, top: 0, width: 200, height: 100 }),
    };
    viewer._basisRight = new Float32Array(3);
    viewer._basisUp = new Float32Array(3);

    // The cursor sits 50 px right of centre, which is 10 world units out on
    // the target plane; halving the distance must halve that offset.
    viewer._zoomBy(0.5, 150, 50);
    const zoomed = { target: Array.from(viewer.camera.target), distance: viewer.camera.distance };

    // A scene far larger than the old fixed 1000 clamp.
    viewer.scene = { aabb: { min: [-3000, -3000, -3000], max: [3000, 3000, 3000] } };
    viewer.canvas.width = 200;
    viewer._fitCameraToScene();
    const fitted = viewer.camera.distance;
    viewer._zoomBy(1.2);
    return { zoomed, fitted, zoomedOut: viewer.camera.distance };
  });

  expect(state.zoomed.distance).toBeCloseTo(5);
  expect(state.zoomed.target[0]).toBeCloseTo(5);
  expect(state.zoomed.target[1]).toBeCloseTo(0);
  expect(state.zoomedOut).toBeCloseTo(state.fitted * 1.2);
});

test('viewport movement keys fly the orbit target along the camera axes', async ({ page }) => {
  await page.goto('/index.html');
  const state = await page.evaluate(async () => {
    const { Viewer } = await import('/viewer.js' as string);
    const viewer = Object.create(Viewer.prototype);
    viewer.camera = {
      target: new Float32Array([0, 0, 0]),
      distance: 10,
      azimuth: 0,
      elevation: Math.PI * 0.4,
      fov: Math.PI * 0.5,
    };
    viewer._basisRight = new Float32Array(3);
    viewer._basisUp = new Float32Array(3);
    viewer._basisForward = new Float32Array(3);
    viewer._pivotScratch = new Float32Array(3);
    viewer._navFast = false;
    viewer._navSlow = false;

    // 0.4 * distance * dt = 0.4 world units per step, along the pitched view
    // direction rather than the ground plane.
    viewer._navKeys = new Set(['KeyW']);
    viewer._applyKeyboardNavigation(0.1);
    const forward = Array.from(viewer.camera.target);

    viewer.camera.target.set([0, 0, 0]);
    viewer._navKeys = new Set(['KeyE']);
    viewer._applyKeyboardNavigation(0.1);
    const lifted = Array.from(viewer.camera.target);

    viewer._navKeys = new Set(['ArrowUp']);
    viewer._applyKeyboardNavigation(0.1);
    const elevation = viewer.camera.elevation;
    viewer._navKeys = new Set(['ArrowRight']);
    viewer._applyKeyboardNavigation(0.1);
    return { forward, lifted, elevation, azimuth: viewer.camera.azimuth };
  });

  const pitch = Math.PI * 0.4;
  // Camera forward at azimuth 0 is (0, -sin(pitch), -cos(pitch)); its up is
  // perpendicular to that, in the same vertical plane.
  expect(state.forward[0]).toBeCloseTo(0);
  expect(state.forward[1]).toBeCloseTo(-0.4 * Math.sin(pitch));
  expect(state.forward[2]).toBeCloseTo(-0.4 * Math.cos(pitch));
  expect(state.lifted[1]).toBeCloseTo(0.4 * Math.cos(pitch));
  expect(state.lifted[2]).toBeCloseTo(-0.4 * Math.sin(pitch));
  // Arrow Up raises the camera, matching the sign the mouse now uses.
  expect(state.elevation).toBeCloseTo(pitch + 0.12);
  expect(state.azimuth).toBeCloseTo(-0.12);
});

test('preview seek applies the selected animation frame immediately', async ({ page }) => {
  await page.goto('/index.html');
  const state = await page.evaluate(async () => {
    const { Viewer } = await import('/viewer.js' as string);
    const viewer = Object.create(Viewer.prototype);
    const node = {
      localMatrix: new Float32Array(16),
      trs: {
        translation: new Float32Array([0, 0, 0]),
        rotation: new Float32Array([0, 0, 0, 1]),
        scale: new Float32Array([1, 1, 1]),
      },
    };
    viewer.scene = {
      animations: [{
        duration: 2,
        channels: [{
          node,
          path: 'translation',
          targetCount: 3,
          sampler: {
            input: new Float32Array([0, 2]),
            output: new Float32Array([0, 0, 0, 4, 2, -2]),
            interpolation: 'LINEAR',
          },
        }],
      }],
    };
    viewer.animation = { clipIndex: 0, time: 0 };

    const applied = viewer.seekAnimation(1);
    return {
      applied,
      time: viewer.animation.time,
      translation: Array.from(node.trs.translation),
      localMatrix: node.localMatrix,
    };
  });

  expect(state.applied).toBe(true);
  expect(state.time).toBe(1);
  expect(state.translation).toEqual([2, 1, -1]);
  expect(state.localMatrix).toBeNull();
});

test('manual camera interaction synchronizes the Auto-rotate button', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'Box', 'glTF_Binary', 'Box.glb'),
  );
  await expect(page.locator('#console')).toContainText('Preview ready');

  const autoRotate = page.locator('#viewer-autorotate');
  await autoRotate.click();
  await expect(autoRotate).toHaveAttribute('aria-pressed', 'true');
  await expect(autoRotate).toHaveClass(/active/);

  const canvas = page.locator('#viewer-canvas');
  const box = await canvas.boundingBox();
  expect(box).not.toBeNull();
  await page.mouse.move(box!.x + box!.width * 0.5, box!.y + box!.height * 0.5);
  await page.mouse.down();
  await page.mouse.move(box!.x + box!.width * 0.55, box!.y + box!.height * 0.5);
  await page.mouse.up();

  await expect(autoRotate).toHaveAttribute('aria-pressed', 'false');
  await expect(autoRotate).not.toHaveClass(/active/);
});

test('the viewer redraws on its own when the scene or a display flag changes', async ({ page }) => {
  await page.goto('/index.html');
  const result = await page.evaluate(async () => {
    const [{ Viewer }, { buildSceneFromMeshes }] = await Promise.all([
      import('/viewer.js' as string),
      import('/mesh-loader.js' as string),
    ]);
    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    const scene = await buildSceneFromMeshes({
      meshes: [{
        positions: [-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0],
        normals: [0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1],
        indices: [0, 1, 2, 0, 2, 3],
      }],
    });

    // Deliberately never calls viewer._render(): the loop has to notice each
    // change by itself, which is what makes idle frames skippable.
    const nextFrames = (count: number) => new Promise<void>((resolve) => {
      let remaining = count;
      const step = () => (remaining-- > 0 ? requestAnimationFrame(step) : resolve());
      step();
    });
    const sample = async () => {
      await nextFrames(3);
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(32, 32, 1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba);
      return Array.from(rgba);
    };

    viewer.setScene(scene);
    viewer.showGrid = false;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 3;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;
    viewer.invalidate();
    const afterScene = await sample();

    viewer.baseColorOnly = true;
    const afterFlag = await sample();

    // An idle viewer must keep the last frame rather than clearing it.
    const whileIdle = await sample();

    viewer.dispose();
    canvas.remove();
    return { afterScene, afterFlag, whileIdle };
  });

  // The quad is lit and facing the camera, so the sampled texel is opaque.
  expect(result.afterScene[3]).toBe(255);
  expect(Math.max(...result.afterScene.slice(0, 3))).toBeGreaterThan(0);
  // Base color bypasses the preview lighting, so the same texel changes.
  expect(result.afterFlag).not.toEqual(result.afterScene);
  expect(result.whileIdle).toEqual(result.afterFlag);
});

test('preview Base color bypasses environment lighting and studio IBL has usable exposure', async ({ page }) => {
  await page.goto('/index.html');
  const pixels = await page.evaluate(async () => {
    const [{ Viewer }, { buildSceneFromMeshes }] = await Promise.all([
      import('/viewer.js' as string),
      import('/mesh-loader.js' as string),
    ]);
    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    const scene = await buildSceneFromMeshes({
      meshes: [{
        positions: [-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0],
        normals: [0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1],
        indices: [0, 1, 2, 0, 2, 3],
      }],
    });
    viewer.setScene(scene);
    viewer.baseColorOnly = true;
    viewer.showGrid = false;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 3;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;
    const sample = () => {
      viewer._render();
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(32, 32, 1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba);
      return Array.from(rgba);
    };
    const baseColor = sample();
    viewer.baseColorOnly = false;
    Object.assign(scene.materials[0], {
      baseColorFactor: [1, 1, 1, 1], metallic: 0, roughness: 1,
    });
    const whiteRough = sample();
    scene.materials[0].baseColorFactor = [0.5, 0.5, 0.5, 1];
    const grayRough = sample();
    Object.assign(scene.materials[0], {
      baseColorFactor: [1, 1, 1, 1], roughness: 0.5,
    });
    const whiteMedium = sample();
    Object.assign(scene.materials[0], {
      baseColorFactor: [0.8, 0.8, 0.8, 1], metallic: 1,
    });
    const metalMedium = sample();
    viewer.dispose();
    canvas.remove();
    return { baseColor, whiteRough, grayRough, whiteMedium, metalMedium };
  });

  expect(pixels.baseColor[0]).toBe(255);
  expect(pixels.baseColor[1]).toBe(pixels.baseColor[0]);
  expect(pixels.baseColor[2]).toBe(pixels.baseColor[0]);
  expect(pixels.baseColor[3]).toBe(255);
  const displayLuminance = ([red, green, blue]: number[]) => 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  expect(displayLuminance(pixels.whiteRough)).toBeGreaterThan(155);
  expect(displayLuminance(pixels.whiteRough)).toBeLessThan(220);
  expect(displayLuminance(pixels.grayRough)).toBeGreaterThan(105);
  expect(displayLuminance(pixels.metalMedium)).toBeGreaterThan(105);
  expect(Math.max(...pixels.whiteMedium.slice(0, 3))).toBeLessThan(240);
});

test('preview smoothing preserves authored 90-degree creases', async ({ page }) => {
  await page.goto('/index.html');
  const normals = await page.evaluate(async () => {
    const { buildSmoothNormalAttribute } = await import('/viewer.js' as string);
    const positions = new Float32Array([
      0, 0, 0, 1, 0, 0, 0, 1, 0,
      0, 0, 0, 0, 0, 1, 1, 0, 0,
    ]);
    const sourceNormals = new Float32Array([
      0, 0, 1, 0, 0, 1, 0, 0, 1,
      0, 1, 0, 0, 1, 0, 0, 1, 0,
    ]);
    const attribute = buildSmoothNormalAttribute({
      mode: 4,
      attributes: {
        POSITION: { bytes: positions, componentType: 5126, components: 3, count: 6 },
        NORMAL: { bytes: sourceNormals, componentType: 5126, components: 3, count: 6 },
      },
      indices: { bytes: new Uint8Array([0, 1, 2, 3, 4, 5]), componentType: 5121, count: 6 },
    });
    return Array.from(attribute.bytes);
  });

  expect(normals.slice(0, 3)).toEqual([0, 0, 1]);
  expect(normals.slice(9, 12)).toEqual([0, 1, 0]);
});

test('scaled cube fixture uses valid node instances of one mesh', async ({ page }) => {
  await page.goto('/index.html');
  const fixture = path.join(repoRoot, 'testdata', 'CubeScaledInstances', 'glTF');
  const source = Array.from(await readFile(path.join(fixture, 'cube_att.gltf')));
  const buffer = Array.from(await readFile(path.join(fixture, 'buffer0.bin')));
  const result = await page.evaluate(async ({ source, buffer }) => {
    const api = await import('/pkg/gltf.js' as string);
    await api.default();
    const asset = api.GltfAsset.withResources(
      new Uint8Array(source),
      { 'buffer0.bin': new Uint8Array(buffer) },
      '2.0',
    );
    const document = JSON.parse(new TextDecoder().decode(asset.json()));
    const roots = document.scenes?.[document.scene ?? 0]?.nodes ?? [];
    return {
      roots,
      meshNodes: document.nodes.filter((node: any) => node.mesh === 0).length,
      meshes: document.meshes.length,
    };
  }, { source, buffer });

  expect(result).toEqual({ roots: [0], meshNodes: 4, meshes: 1 });
});

test('a Gaussian splat survives a .drc export and opens as a splat again', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  // Every splat the page holds, keyed by where it stands. The export writes
  // the points in spatial order, so they come back in a different order, and
  // position -- written at 16 bits over a grid -- is what identifies them.
  const splatsByPosition = () => page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const cloud = state.currentMeshData?.splats;
    if (!cloud) return null;
    const perSh = cloud.sh.length / cloud.count;
    const byKey: Record<string, { alpha: number; sh: number[] }> = {};
    for (let splat = 0; splat < cloud.count; splat += 1) {
      const key = [0, 1].map((axis) => Math.round(cloud.positions[splat * 3 + axis])).join(',');
      byKey[key] = {
        alpha: cloud.alphas[splat],
        sh: Array.from(cloud.sh.subarray(splat * perSh, (splat + 1) * perSh)),
      };
    }
    return { count: cloud.count, shDegree: cloud.shDegree, byKey };
  });

  const { bytes } = tinySplatPly(64);
  await page.locator('#file-input').setInputFiles({
    name: 'tiny-splat.ply', mimeType: 'application/octet-stream', buffer: bytes,
  });
  await expect.poll(async () => (await splatsByPosition())?.count ?? 0).toBe(64);
  const source = (await splatsByPosition())!;
  expect(source.shDegree).toBe(3);

  await page.locator('[data-choice-for="export-format"] [data-value="drc"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const payload = await readFile((await (await downloadPromise).path())!);
  await expect(page.locator('#console')).toContainText('written with its own measured budget');

  await page.locator('#file-input').setInputFiles({
    name: 'tiny-splat.drc', mimeType: 'application/octet-stream', buffer: payload,
  });
  await expect(page.locator('#file-name')).toContainText('tiny-splat.drc');
  await expect.poll(async () => (await splatsByPosition())?.count ?? 0).toBe(64);
  const decoded = (await splatsByPosition())!;
  expect(decoded.shDegree).toBe(3);
  expect(Object.keys(decoded.byKey).sort()).toEqual(Object.keys(source.byKey).sort());

  let alphaError = 0;
  let shError = 0;
  for (const [key, original] of Object.entries(source.byKey)) {
    const back = decoded.byKey[key];
    alphaError = Math.max(alphaError, Math.abs(back.alpha - original.alpha));
    original.sh.forEach((value, index) => {
      shError = Math.max(shError, Math.abs(back.sh[index] - value));
    });
  }
  // Opacity at ten bits of a seven-unit logit range is a half-step of 0.0034
  // in the logit, and alpha moves by at most a quarter of that: 0.00086. At
  // eight bits the same bound is 0.0034, so this also says the budget reached
  // opacity.
  expect(alphaError).toBeLessThan(0.0009);
  // The harmonics at six bits of a 0.4-wide range are a step of 0.0063, so
  // nothing may move by more than half of one, 0.0032. And something must
  // move by clearly more than eight bits would allow -- whose half-step here
  // is 0.0008 -- or the budget never reached them and they went out at the
  // same bits as everything else.
  expect(shError).toBeLessThan(0.0035);
  expect(shError).toBeGreaterThan(0.0015);
});

test('a Gaussian splat survives a PLY export exactly', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  // Every property of every splat, keyed by position, as the page read it.
  const splats = () => page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const cloud = state.currentMeshData?.splats;
    if (!cloud) return null;
    return {
      count: cloud.count,
      shDegree: cloud.shDegree,
      values: [cloud.positions, cloud.scales, cloud.rotations, cloud.alphas, cloud.dc, cloud.sh]
        .map((array: Float32Array) => Array.from(array)),
    };
  });

  const { bytes } = tinySplatPly(64);
  await page.locator('#file-input').setInputFiles({
    name: 'tiny-splat.ply', mimeType: 'application/octet-stream', buffer: bytes,
  });
  await expect.poll(async () => (await splats())?.count ?? 0).toBe(64);
  const source = (await splats())!;

  await page.locator('[data-choice-for="export-format"] [data-value="ply"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const written = await readFile((await (await downloadPromise).path())!);
  // Binary, and nothing reported as dropped: every property had a name.
  expect(written.subarray(0, 64).toString('latin1')).toContain('binary_little_endian');
  await expect(page.locator('#console')).not.toContainText('has nowhere for');

  await page.locator('#file-input').setInputFiles({
    name: 'tiny-splat-out.ply', mimeType: 'application/octet-stream', buffer: written,
  });
  await expect(page.locator('#file-name')).toContainText('tiny-splat-out.ply');
  await expect.poll(async () => (await splats())?.count ?? 0).toBe(64);
  // PLY is not quantized and does not reorder, so this is equality, not a
  // tolerance: the splat that went out is the splat that came back.
  expect(await splats()).toEqual(source);
});

/** The splat cloud the page holds, every field as plain numbers. */
async function loadedSplatCloud(page: Page) {
  return page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const cloud = state.currentMeshData?.splats;
    if (!cloud) return null;
    const plain = (array: Float32Array) => Array.from(array);
    return {
      count: cloud.count,
      shDegree: cloud.shDegree,
      colorSpace: cloud.colorSpace,
      positions: plain(cloud.positions),
      scales: plain(cloud.scales),
      rotations: plain(cloud.rotations),
      alphas: plain(cloud.alphas),
      dc: plain(cloud.dc),
      sh: plain(cloud.sh),
      shFrame: plain(cloud.shFrame),
    };
  });
}

test('a KHR_gaussian_splatting glTF reads as the same splats as the PLY it came from', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  await page.locator('#file-input').setInputFiles({
    name: 'tiny-splat.ply', mimeType: 'application/octet-stream', buffer: tinySplatPly(64).bytes,
  });
  await expect.poll(async () => (await loadedSplatCloud(page))?.count ?? 0).toBe(64);
  const fromPly = (await loadedSplatCloud(page))!;

  await page.locator('#file-input').setInputFiles({
    name: 'tiny-splat.gltf', mimeType: 'model/gltf+json', buffer: Buffer.from(tinySplatGltf(64)),
  });
  await expect(page.locator('#file-name')).toContainText('tiny-splat.gltf');
  await expect.poll(async () => (await loadedSplatCloud(page))?.count ?? 0).toBe(64);
  const fromGltf = (await loadedSplatCloud(page))!;
  await expect(page.locator('#console')).not.toContainText('Unsupported glTF extensions');

  expect(fromGltf.shDegree).toBe(3);
  expect(fromGltf.colorSpace).toBe('srgb');
  // The glTF quaternion is local. Apply the node's half turn about X to
  // compare it with the orientation already upright in the PLY cloud.
  for (let at = 0; at < fromGltf.rotations.length; at += 4) {
    const [w, x, y, z] = fromGltf.rotations.slice(at, at + 4);
    fromGltf.rotations.splice(at, 4, -x, w, -z, y);
  }
  for (const field of ['positions', 'scales', 'rotations', 'alphas', 'dc', 'sh', 'shFrame'] as const) {
    const worst = fromPly[field].reduce((max, value, index) =>
      Math.max(max, Math.abs(value - fromGltf[field][index])), 0);
    expect(fromGltf[field].length, field).toBe(fromPly[field].length);
    expect(worst, field).toBeLessThan(1e-6);
  }
});

type SplatFile = string | { name: string; mimeType: string; buffer: Buffer };

async function splatPixels(page: Page, file: SplatFile, azimuth: number, count = 64) {
  const input = typeof file === 'string'
    ? { name: `splat-${azimuth.toFixed(3)}.gltf`, mimeType: 'model/gltf+json', buffer: Buffer.from(file) }
    : file;
  await page.locator('#file-input').setInputFiles(input);
  await expect.poll(async () => (await loadedSplatCloud(page))?.count ?? 0).toBe(count);
  return page.evaluate((azimuth) => new Promise<number[]>((resolve) => {
    requestAnimationFrame(async () => {
      const { state } = await import('/app/state.js' as string);
      const viewer = state.viewer;
      viewer.showGrid = false;
      viewer.autoRotate = false;
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 14;
      viewer.camera.azimuth = azimuth;
      viewer.camera.elevation = 0.3;
      viewer._render();
      const { gl } = viewer;
      const pixels = new Uint8Array(gl.drawingBufferWidth * gl.drawingBufferHeight * 4);
      gl.readPixels(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      resolve(Array.from(pixels));
    });
  }), azimuth);
}

test('a splat node rotated by a quarter turn draws what a camera turned by it sees', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  // The same scene twice: once under a node with no rotation, once under a
  // node turned a quarter about Y. Seen from a camera orbited by that same
  // quarter, the second must look like the first -- positions, orientations
  // and the harmonics' frame all included.
  //
  // Neither is turned upright, on purpose. Every half turn is a symmetric
  // matrix, and so is a half turn about X followed by any turn about Y, so a
  // test built on the upright turn cannot tell a harmonic frame from its
  // transpose. A quarter turn about Y alone can: measured, the transposed frame
  // moves a channel by up to 47 and ten thousand channels by more than 8.
  const s = Math.SQRT1_2;
  const quarterAboutY = [0, s, 0, s];

  const azimuth = 0.7;
  const plain = await splatPixels(page, tinySplatGltf(64, [0, 0, 0, 1]), azimuth);
  const turned = await splatPixels(page, tinySplatGltf(64, quarterAboutY), azimuth + Math.PI / 2);

  // A frame with nothing in it would match anything.
  const drawn = plain.filter((value, index) => index % 4 !== 3 && value > 16).length;
  expect(drawn).toBeGreaterThan(plain.length / 50);
  let worst = 0;
  for (let index = 0; index < plain.length; index += 1) {
    if (index % 4 === 3) continue;
    worst = Math.max(worst, Math.abs(plain[index] - turned[index]));
  }
  // Not zero: a quarter turn is exact on paper and not in floating point, and
  // splats of nearly equal depth can trade places in the bucketed sort, which
  // moves a channel by up to 6 where they overlap. The transposed frame moves
  // one by 47.
  expect(worst).toBeLessThanOrEqual(8);
});

test('splat instance lighting is independent of node enumeration', async ({ page }) => {
  // This test reads back four full WebGL frames. Keep SwiftShader's drawing
  // buffer small so the pixel comparisons fit comfortably inside the test
  // timeout on slower CI runners.
  await page.setViewportSize({ width: 512, height: 384 });
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const scene = JSON.parse(tinySplatGltf(64, [0, 0, 1, 0]));
  // The second instance lies outside the camera frustum. Swapping the two
  // nodes leaves both world transforms and every visible splat unchanged.
  scene.nodes.push({ mesh: 0, translation: [100, 0, 0] });
  scene.scenes[0].nodes.push(1);
  const first = await splatPixels(page, JSON.stringify(scene), 0.7, 128);
  scene.nodes.reverse();
  // A reload must complete even though both scenes have the same count.
  await splatPixels(page, tinySplatGltf(64), 0.7);
  const second = await splatPixels(page, JSON.stringify(scene), 0.7, 128);
  const changed = first.filter((v, i) => i % 4 !== 3 && v !== second[i]).length;
  // Control for culling, depth sorting and page reloads with the same frames.
  scene.nodes[0].rotation = scene.nodes[1].rotation;
  await splatPixels(page, tinySplatGltf(64), 0.7);
  const controlA = await splatPixels(page, JSON.stringify(scene), 0.7, 128);
  scene.nodes.reverse();
  await splatPixels(page, tinySplatGltf(64), 0.7);
  const controlB = await splatPixels(page, JSON.stringify(scene), 0.7, 128);
  expect(controlA.every((v, i) => v === controlB[i])).toBe(true);
  expect(changed).toBe(0);
});

test('a splat under non-uniform scale renders its full covariance', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const scene = JSON.parse(tinySplatGltf(1, [0, 0, 0, 1]));
  const uri: string = scene.buffers[0].uri;
  const bin = Buffer.from(uri.slice(uri.indexOf(',') + 1), 'base64');
  delete scene.buffers[0].uri;
  const attributes = scene.meshes[0].primitives[0].attributes;
  const prefix = 'KHR_gaussian_splatting:';
  const write = (semantic: string, values: number[]) => {
    const { bufferView } = scene.accessors[attributes[semantic]];
    const { byteOffset } = scene.bufferViews[bufferView];
    values.forEach((value, index) => bin.writeFloatLE(value, byteOffset + index * 4));
  };
  const file = (name: string) => ({
    name, mimeType: 'model/gltf-binary', buffer: glbOf(scene, bin),
  });
  write('POSITION', [0, 0, 0]);
  scene.accessors[attributes.POSITION].min = scene.accessors[attributes.POSITION].max = [0, 0, 0];
  write(prefix + 'OPACITY', [1]);
  write(prefix + 'SH_DEGREE_0_COEF_0', [1, 0.5, 0]);
  for (const semantic of Object.keys(attributes)) {
    if (/SH_DEGREE_[123]/.test(semantic)) delete attributes[semantic];
  }
  write(prefix + 'SCALE', [0.9, 0.3, 0.3]);
  write(prefix + 'ROTATION', [0, 0, Math.sin(Math.PI / 8), Math.cos(Math.PI / 8)]);
  scene.nodes[0].scale = [2, 3, 1];
  const transformed = await splatPixels(page, file('scaled-covariance.glb'), 0.7, 1);

  // Diagonalize the analytic XY covariance [[20,24],[24,45]].
  const separation = Math.hypot(20 - 45, 2 * 24);
  const angle = Math.atan2(2 * 24, 20 - 45) / 2;
  delete scene.nodes[0].scale;
  write(prefix + 'SCALE', [Math.sqrt((65 + separation) / 2) * 0.3, Math.sqrt((65 - separation) / 2) * 0.3, 0.3]);
  write(prefix + 'ROTATION', [0, 0, Math.sin(angle / 2), Math.cos(angle / 2)]);
  await splatPixels(page, tinySplatGltf(16), 0.7, 16);
  const baked = await splatPixels(page, file('baked-covariance.glb'), 0.7, 1);
  expect(baked.filter((v, i) => i % 4 === 0 && v > 64).length).toBeGreaterThan(100);
  // Allow one output code value for rounding across the Float32 and 8-bit boundaries.
  expect(transformed.reduce((worst, v, i) => Math.max(worst, Math.abs(v - baked[i])), 0)).toBeLessThanOrEqual(1);
});

/** Assembled GLB bytes: JSON chunk padded to four, BIN chunk zero-padded. */
function glbOf(json: object, bin: Buffer): Buffer {
  const jsonChunk = Buffer.from(JSON.stringify(json));
  const padded = Buffer.concat([jsonChunk, Buffer.alloc((4 - (jsonChunk.length % 4)) % 4, 0x20)]);
  // The chunk header states the padded length; the buffer's own byteLength
  // stays logical, so trailing pad bytes belong to no bufferView.
  const binPadded = Buffer.concat([bin, Buffer.alloc((4 - (bin.length % 4)) % 4)]);
  const header = Buffer.alloc(12);
  header.write('glTF');
  header.writeUInt32LE(2, 4);
  header.writeUInt32LE(12 + 8 + padded.length + 8 + binPadded.length, 8);
  const jsonHeader = Buffer.alloc(8);
  jsonHeader.writeUInt32LE(padded.length, 0);
  jsonHeader.write('JSON', 4);
  const binHeader = Buffer.alloc(8);
  binHeader.writeUInt32LE(binPadded.length, 0);
  binHeader.write('BIN\0', 4);
  return Buffer.concat([header, jsonHeader, padded, binHeader, binPadded]);
}

const mixedSplatPath = path.join(repoRoot, 'proposals/gaussian-splatting-draco/mixed.glb');

/** The same mixed scene with ordinary interleaved accessors for splats. */
function sourceMixedSplatFile(): SplatFile {
  const file = readFileSync(mixedSplatPath);
  const end = 20 + file.readUInt32LE(12);
  const doc = JSON.parse(file.subarray(20, end).toString('utf8'));
  const prim = doc.meshes[1].primitives[0];
  const base = 'KHR_gaussian_splatting';
  const child = 'TEST_gaussian_splatting_compression_draco';
  const view = prim.extensions[base].extensions[child].bufferView;
  const offset = doc.bufferViews[view].byteOffset;
  const meshBytes = file.subarray(end + 8, end + 8 + offset);
  const { doc: source, bin: splats } = sourceSplatDoc();
  const bytes = Buffer.concat([meshBytes, splats]);
  const sourceAttributes = source.meshes[0].primitives[0].attributes;
  doc.bufferViews[view] = { ...source.bufferViews[0], byteOffset: offset };
  for (const [semantic, index] of Object.entries<number>(prim.attributes)) {
    doc.accessors[index] = { ...source.accessors[sourceAttributes[semantic]], bufferView: view };
  }
  doc.extensionsUsed = doc.extensionsUsed.filter((name: string) => name !== child);
  doc.extensionsRequired = doc.extensionsRequired.filter((name: string) => name !== child);
  delete prim.extensions[base].extensions;
  doc.buffers[0].byteLength = bytes.length;
  return { name: 'mixed-source.glb', mimeType: 'model/gltf-binary', buffer: glbOf(doc, bytes) };
}

/**
 * `tiny-splat.gltf` as a GLB, preserving the source's interleaved layout.
 */
function sourceSplatDoc() {
  const doc = JSON.parse(
    readFileSync(path.join(repoRoot, 'testdata/GaussianSplats/tiny-splat.gltf'), 'utf8'),
  );
  const bin = readFileSync(path.join(repoRoot, 'testdata/GaussianSplats/tiny-splat.bin'));
  doc.buffers = [{ byteLength: bin.length }];
  return { doc, bin };
}

/** Two overlapping copies, encoded as nodes or EXT_mesh_gpu_instancing. */
function instancedSplatsFile(instanced: boolean): SplatFile {
  const { doc, bin } = sourceSplatDoc();
  const translations = [[0.25, 0, 0.125], [-0.25, 0, -0.125]];
  const rotations = [[0, 0, 0, 1], [0, 0, 1, 0]];
  doc.nodes.push({ children: instanced ? [0] : [0, 2], translation: [0, 0.25, 0] });
  doc.scenes[0].nodes = [1];
  if (!instanced) {
    Object.assign(doc.nodes[0], { translation: translations[0], rotation: rotations[0] });
    doc.nodes.push({ mesh: 0, translation: translations[1], rotation: rotations[1] });
    return { name: 'splat-nodes.glb', mimeType: 'model/gltf-binary', buffer: glbOf(doc, bin) };
  }
  const instances = Buffer.concat([
    Buffer.from(new Float32Array(translations.flat()).buffer),
    Buffer.from(new Int8Array(rotations.flat().map((value) => 127 * value)).buffer),
  ]);
  doc.bufferViews.push(
    { buffer: 0, byteOffset: bin.length, byteLength: 24 },
    { buffer: 0, byteOffset: bin.length + 24, byteLength: 8 },
  );
  doc.accessors.push(
    {
      bufferView: doc.bufferViews.length - 2, componentType: 5126, count: 2,
      type: 'VEC3', min: translations[1], max: translations[0],
    },
    { bufferView: doc.bufferViews.length - 1, componentType: 5120, normalized: true, count: 2, type: 'VEC4' },
  );
  doc.nodes[0].extensions = {
    EXT_mesh_gpu_instancing: {
      attributes: { TRANSLATION: doc.accessors.length - 2, ROTATION: doc.accessors.length - 1 },
    },
  };
  doc.extensionsUsed = [...(doc.extensionsUsed ?? []), 'EXT_mesh_gpu_instancing'];
  doc.extensionsRequired = [...(doc.extensionsRequired ?? []), 'EXT_mesh_gpu_instancing'];
  doc.buffers = [{ byteLength: bin.length + instances.length }];
  return {
    name: 'splat-instanced.glb', mimeType: 'model/gltf-binary', buffer: glbOf(doc, Buffer.concat([bin, instances])),
  };
}

test('a draco-compressed splat primitive renders exactly what the source splats render', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const azimuth = 0.7;
  // The rendered compressed path: the exporter's stream decoded by the reader
  // and drawn, against the same float32 values carried as plain accessors.
  // Lossless decode means the frames match byte for byte.
  const compressed = await splatPixels(page, {
    name: 'mixed.glb', mimeType: 'model/gltf-binary', buffer: readFileSync(mixedSplatPath),
  }, azimuth, 128);
  const drawn = compressed.filter((value, index) => index % 4 !== 3 && value > 16).length;
  expect(drawn).toBeGreaterThan(compressed.length / 50);
  // The cloud the decoded stream produced, captured before the second load
  // replaces it.
  const compressedCloud = await loadedSplatCloud(page);
  // A different count makes the next poll wait for the reload; two 64-splat
  // files back to back would race on the stale count.
  await splatPixels(page, tinySplatGltf(16), azimuth, 16);
  const plain = await splatPixels(page, sourceMixedSplatFile(), azimuth, 128);
  // Clouds first, field by field: a compact diff says whether the reader
  // path or the render path diverges. Pixel arrays are the last word, and
  // their diff is far too large to be the first thing a failure prints.
  const sourceCloud = await loadedSplatCloud(page);
  for (const field of [
    'count', 'shDegree', 'colorSpace', 'positions', 'scales', 'rotations', 'alphas', 'dc', 'sh', 'shFrame',
  ] as const) {
    expect(compressedCloud![field], field).toEqual(sourceCloud![field]);
  }
  expect(compressed).toEqual(plain);
});

test('a mixed splat asset with an unknown required extension is rejected', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const mixed = readFileSync(mixedSplatPath);
  const end = 20 + mixed.readUInt32LE(12);
  const document = JSON.parse(mixed.subarray(20, end).toString('utf8'));
  document.extensionsUsed.push('TEST_unknown_splat_extension');
  document.extensionsRequired.push('TEST_unknown_splat_extension');
  await page.locator('#file-input').setInputFiles({
    name: 'mixed-unknown.glb',
    mimeType: 'model/gltf-binary',
    buffer: glbOf(document, mixed.subarray(end + 8)),
  });
  await expect(page.locator('#console')).toContainText('TEST_unknown_splat_extension');
  expect((await loadedSplatCloud(page))?.count ?? 0).toBe(0);
});

test('a gpu-instanced splat node draws the same overlapping copies as separate nodes', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const azimuth = 0.7;
  const instanced = await splatPixels(page, instancedSplatsFile(true), azimuth, 128);
  await expect(page.locator('#console')).not.toContainText('one copy is');
  await splatPixels(page, tinySplatGltf(16), azimuth, 16);
  const plain = await splatPixels(page, instancedSplatsFile(false), azimuth, 128);
  expect(plain.filter((value, index) => index % 4 !== 3 && value > 64).length).toBeGreaterThan(100);
  expect(instanced).toEqual(plain);
});

test('converter resolves glTF companions and reports decoded geometry', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles([
    path.join(repoRoot, 'testdata', 'Fox', 'glTF', 'Fox.gltf'),
    path.join(repoRoot, 'testdata', 'Fox', 'glTF', 'Fox.bin'),
    path.join(repoRoot, 'testdata', 'Fox', 'glTF', 'Texture.png'),
  ]);

  await expect(page.locator('#file-name')).toHaveText('Fox.gltf (+2 resources)');
  await expect(page.locator('#mesh-count')).toHaveText('1');
  await expect(page.locator('#vertex-count')).toHaveText(/1(?:,|\s)?728/);
  await expect(page.locator('#triangle-count')).toHaveText('576');
  await expect(page.locator('#has-normals')).toHaveText('No');
  await expect(page.locator('#has-uvs')).toHaveText('Yes');
  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#viewer-animation')).toBeVisible();
  await expect(page.locator('#anim-clip')).toHaveValue('0');
  const animationTrigger = page.locator('#anim-clip-trigger');
  await expect(animationTrigger).toContainText('Survey');
  await animationTrigger.click();
  await expect(page.locator('#anim-clip-menu')).toBeVisible();
  await page.locator('#anim-clip-menu .menu-picker-option[data-value="1"]').click();
  await expect(page.locator('#anim-clip')).toHaveValue('1');
  await expect(animationTrigger).toContainText('Walk');
  await expect(animationTrigger).toHaveAttribute('aria-expanded', 'false');
  await animationTrigger.press('ArrowDown');
  await expect(page.locator('#anim-clip')).toHaveValue('2');
  await expect(animationTrigger).toContainText('Run');
  await animationTrigger.press('ArrowUp');
  await expect(page.locator('#anim-clip')).toHaveValue('1');
  await animationTrigger.click();
  const selectedClip = page.locator('#anim-clip-menu .menu-picker-option.selected');
  await selectedClip.press('ArrowDown');
  const runClip = page.locator('#anim-clip-menu .menu-picker-option[data-value="2"]');
  await expect(runClip).toBeFocused();
  await runClip.press('Enter');
  await expect(page.locator('#anim-clip')).toHaveValue('2');
  await expect(animationTrigger).toHaveAttribute('aria-expanded', 'false');
  const smoothNormals = page.locator('#viewer-smooth-normals');
  await expect(smoothNormals).toHaveAttribute('aria-pressed', 'false');
  await smoothNormals.click();
  await expect(smoothNormals).toHaveAttribute('aria-pressed', 'true');
  await smoothNormals.click();
  await expect(smoothNormals).toHaveAttribute('aria-pressed', 'false');
  const webglError = await page.evaluate(
    () => (document.getElementById('viewer-canvas') as HTMLCanvasElement | null)?.getContext('webgl2')?.getError(),
  );
  expect(webglError).toBe(0);

  const dracoToggle = page.locator('#use-draco');
  if (await dracoToggle.isEnabled()) {
    await expect(dracoToggle).toBeChecked();
  } else {
    await expect(dracoToggle).not.toBeChecked();
  }
  const downloadPromise = page.waitForEvent('download');
  await page.getByRole('button', { name: '⬇ Convert & Download' }).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toBe('export.glb');
  if (await dracoToggle.isEnabled()) {
    const downloadedPath = await download.path();
    expect(downloadedPath).not.toBeNull();
    const decoded = await decodeFirstDracoPrimitive(await readFile(downloadedPath!));
    // Fox.gltf ships one vertex per corner -- 1,728 of them for 576 triangles,
    // 1,294 of which duplicate another exactly. Encoding merges them, as C++
    // Draco does, so the payload carries the 434 the geometry actually has.
    // The source count above stays 1,728: that is what the file holds.
    expect(decoded.points).toBe(434);
    expect(decoded.faces).toBe(576);
    expect(decoded.declaredPoints).toBe(decoded.points);
    expect(decoded.declaredIndices).toBe(decoded.faces * 3);
  }
  await expect(page.locator('#console')).toContainText(
    (await dracoToggle.isEnabled())
      ? 'Document compressed with Draco and exported as GLB'
      : 'Document packaged and exported as GLB',
  );
});

test('preview applies KHR_texture_transform', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fixture = path.join(repoRoot, 'testdata', 'glTF', 'TextureTransformTestWithRequired');
  await page.locator('#file-input').setInputFiles([
    path.join(fixture, 'TextureTransformTestWithRequired.gltf'),
    path.join(fixture, 'TextureTransformTest.bin'),
    path.join(fixture, 'UV.png'),
    path.join(fixture, 'Arrow.png'),
    path.join(fixture, 'Correct.png'),
    path.join(fixture, 'NotSupported.png'),
    path.join(fixture, 'Error.png'),
  ]);

  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Unsupported glTF extensions ignored: KHR_texture_transform');
  await expect(page.locator('#console')).not.toContainText('Model requires extensions that this viewer ignores');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
});

test('preview loads metallic-roughness and emissive PBR textures', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fixture = path.join(repoRoot, 'testdata', 'Lantern', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fixture, 'Lantern.gltf'),
    path.join(fixture, 'Lantern.bin'),
    path.join(fixture, 'Lantern_baseColor.png'),
    path.join(fixture, 'Lantern_roughnessMetallic.png'),
    path.join(fixture, 'Lantern_normal.png'),
    path.join(fixture, 'Lantern_emissive.png'),
  ]);

  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
  await expect(page.locator('#console')).not.toContainText('Skipped primitive');
});

// Both alternate image sources take the same path — the viewer names a MIME
// type and the browser decodes it — so they are checked the same way rather
// than twice over in prose. The fixtures are the same image, which is what
// makes one set of expected pixels legitimate for both.
const IMAGE_SOURCES = [
  { extension: 'EXT_texture_webp', file: 'quadrants.webp', mimeType: 'image/webp' },
  { extension: 'EXT_texture_avif', file: 'quadrants.avif', mimeType: 'image/avif' },
];

for (const source of IMAGE_SOURCES) {
  test(`preview decodes an ${source.extension} source into the right pixels`, async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fixture = path.join(repoRoot, 'testdata', 'textures');
  await page.locator('#file-input').setInputFiles([
    path.join(fixture, `quadrants-${source.mimeType.slice('image/'.length)}.gltf`),
    path.join(fixture, source.file),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');

  // Everything else about these codecs is checked without a browser: that the
  // extension is read as an image source, that the type survives the document
  // model, that content sniffing agrees with the declared type. None of it
  // touches a decoder, because Node has none. This does — the codec belongs to
  // the host, and the only way to find out whether the host used it is to ask
  // for the pixels back.
  const decoded = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const texture = state.viewer.scene.textures.find((entry: any) => entry && entry.image);
    if (!texture) return { found: false };

    const canvas = document.createElement('canvas');
    canvas.width = texture.image.width;
    canvas.height = texture.image.height;
    const context = canvas.getContext('2d', { willReadFrequently: true })!;
    context.drawImage(texture.image, 0, 0);
    const at = (x: number, y: number) => Array.from(context.getImageData(x, y, 1, 1).data).slice(0, 3);

    const quarter = Math.floor(canvas.width / 4);
    const threeQuarters = Math.floor((canvas.width * 3) / 4);
    return {
      found: true,
      mimeType: texture.mimeType,
      size: [canvas.width, canvas.height],
      topLeft: at(quarter, quarter),
      topRight: at(threeQuarters, quarter),
      bottomLeft: at(quarter, threeQuarters),
      bottomRight: at(threeQuarters, threeQuarters),
      uploaded: state.viewer.glResources.textures.filter(Boolean).length,
    };
  });

  expect(decoded.found).toBe(true);
  expect(decoded.mimeType).toBe(source.mimeType);
  expect(decoded.size).toEqual([64, 64]);
  // The fixture's own quadrants, stated here rather than read from the encoded
  // file, which would be circular. testdata/textures/quadrants.png is the same
  // image if they ever need re-reading by eye. Both fixtures are exact, so
  // there is nothing to tolerate: an off-by-one here means a colour conversion
  // nobody asked for.
  expect(decoded.topLeft).toEqual([220, 40, 40]);
  expect(decoded.topRight).toEqual([40, 200, 60]);
  expect(decoded.bottomLeft).toEqual([50, 90, 230]);
  expect(decoded.bottomRight).toEqual([240, 220, 40]);
  expect(decoded.uploaded).toBeGreaterThan(0);

  // And the extension is not merely tolerated: a source the viewer could not
  // read would be reported, and this asset has no fallback image to fall back
  // to.
  await expect(page.locator('#console')).not.toContainText('requires a transcoder');
  await expect(page.locator('#console')).not.toContainText(source.extension);
  });
}

test('preview uploads its textures to the GPU', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fixture = path.join(repoRoot, 'testdata', 'Lantern', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fixture, 'Lantern.gltf'),
    path.join(fixture, 'Lantern.bin'),
    path.join(fixture, 'Lantern_baseColor.png'),
    path.join(fixture, 'Lantern_roughnessMetallic.png'),
    path.join(fixture, 'Lantern_normal.png'),
    path.join(fixture, 'Lantern_emissive.png'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');

  // Decoding a bitmap is not the same as handing it to WebGL: a scene can
  // carry every image and still draw untextured, which is what an untextured
  // model looks like — flat white.
  const textures = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const scene = state.viewer.scene;
    const gl = state.viewer.glResources.textures;
    return {
      withBitmap: scene.textures.filter((t: any) => t && t.image).length,
      uploaded: gl.filter(Boolean).length,
      distinct: new Set(gl.filter(Boolean)).size,
    };
  });
  expect(textures.withBitmap).toBeGreaterThan(0);
  expect(textures.uploaded).toBe(textures.withBitmap);
  // One GL texture per distinct image and sampler, not one per slot.
  expect(textures.distinct).toBeLessThanOrEqual(textures.uploaded);
});

test('preview loads normal and occlusion PBR textures', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fixture = path.join(repoRoot, 'testdata', 'SphereAllSame');
  await page.locator('#file-input').setInputFiles([
    path.join(fixture, 'sphere_texture_all.gltf'),
    path.join(fixture, 'buffer0.bin'),
    path.join(fixture, '256x256_all_orange.png'),
    path.join(fixture, '256x256_all_blue.png'),
    path.join(fixture, '256x256_all_red.png'),
    path.join(fixture, '256x256_all_green.png'),
  ]);

  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
  await expect(page.locator('#console')).not.toContainText('Skipped primitive');
});

test('converter explains a missing external glTF buffer', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'Fox', 'glTF', 'Fox.gltf'),
  );

  // Said twice over, and the first is the useful one: the reader names what it
  // could not resolve, but the intake knows before anything is opened, because
  // it looked the URI up in the selection and did not find it.
  await expect(page.locator('#console')).toContainText(
    'Referenced file not in the selection: Fox.bin',
  );
  await expect(page.locator('#console')).toContainText('External resource denied: Fox.bin');
  // And said once: the intake names the gesture that supplies it, so the error
  // below carries no advice of its own.
  await expect(page.locator('#console')).toContainText(
    'They are not part of a single-file selection: drop the folder that holds the model',
  );
  await expect(page.locator('#console')).not.toContainText('Drop the whole folder instead');
  await expect(page.locator('#console')).not.toContainText('undefined');
});

test('3D preview renders a GLB into the WebGL2 canvas', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'Box', 'glTF_Binary', 'Box.glb'),
  );

  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Skipped primitive');
  await expect(page.locator('#console')).not.toContainText('Preview failed');

  const baseColor = page.locator('#viewer-base-color');
  await expect(baseColor).toHaveAttribute('aria-pressed', 'false');
  await baseColor.click();
  await expect(baseColor).toHaveAttribute('aria-pressed', 'true');
  await expect(baseColor).toHaveClass(/active/);

  const hasContext = await page.evaluate(() => {
    const canvas = (document.getElementById('viewer-canvas') as HTMLCanvasElement | null);
    const gl = canvas && canvas.getContext('webgl2');
    return Boolean(gl);
  });
  expect(hasContext).toBe(true);

  const webglError = await page.evaluate(() => {
    const gl = (document.getElementById('viewer-canvas') as HTMLCanvasElement | null)?.getContext('webgl2');
    return gl?.getError();
  });
  expect(webglError).toBe(0);

  await expect(page.locator('#console')).not.toContainText('undefined');
});

test('mobile preview height remains stable after clearing a desktop-loaded file', async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'Box', 'glTF_Binary', 'Box.glb'),
  );
  await expect(page.locator('#console')).toContainText('Preview ready');

  await page.setViewportSize({ width: 800, height: 900 });
  const loadedHeight = await page.locator('#viewer-section').evaluate((element) => element.getBoundingClientRect().height);
  await page.locator('#clear-file').click();
  await expect(page.locator('#drop-zone')).toBeVisible();
  const clearedHeight = await page.locator('#viewer-section').evaluate((element) => element.getBoundingClientRect().height);

  expect(Math.abs(loadedHeight - clearedHeight)).toBeLessThan(1);
  await expect(page.locator('#drop-zone')).toHaveCSS('display', 'grid');
});

test('converter exports a glTF document through the FBX writer', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'Box', 'glTF_Binary', 'Box.glb'),
  );

  await expect(page.locator('#console')).toContainText('Preview ready');
  await page.locator('[data-choice-for="export-format"] [data-value="fbx"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toBe('export.fbx');

  const downloadedPath = await download.path();
  expect(downloadedPath).not.toBeNull();
  const bytes = await readFile(downloadedPath!);
  expect(bytes.subarray(0, 21).toString('binary')).toBe('Kaydara FBX Binary  \u0000');
  await expect(page.locator('#console')).toContainText('Export complete!');
  await expect(page.locator('#console')).not.toContainText('Document export to FBX is not supported');

  await page.locator('#file-input').setInputFiles({
    name: 'roundtrip.fbx',
    mimeType: 'application/octet-stream',
    buffer: bytes,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed roundtrip.fbx');
  await expect(page.locator('#console')).not.toContainText('Failed to parse file');
});

test('preview renders a glTF morph target animation', async ({ page }) => {
  const pageErrors: string[] = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));

  await page.goto('/index.html');
  await waitForConverterReady(page);
  const fixture = path.join(repoRoot, 'testdata', 'KhronosSampleModels', 'AnimatedMorphCube', 'glTF');
  await page.locator('#file-input').setInputFiles([
    path.join(fixture, 'AnimatedMorphCube.gltf'),
    path.join(fixture, 'AnimatedMorphCube.bin'),
  ]);

  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#viewer-animation')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('weights channels are not supported');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
  await page.waitForTimeout(100);
  expect(pageErrors).toEqual([]);

  const webglError = await page.evaluate(() => {
    const gl = (document.getElementById('viewer-canvas') as HTMLCanvasElement | null)?.getContext('webgl2');
    return gl?.getError();
  });
  expect(webglError).toBe(0);
});

test('preview animates every target of a long morph cycle', async ({ page }) => {
  await page.goto('/index.html');
  const samples = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);

    const TARGETS = 6;
    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number) => ({
      bytes: bytes(values), componentType: 5126, components, count: values.length / components,
    });
    // Every target sweeps the quad far off screen, so a frame that drops its
    // target is visible as the quad still covering the sampled pixel.
    const offScreen = accessor(new Float32Array(Array.from(
      { length: 12 }, (_, i) => (i % 3 === 1 ? 100 : 0),
    )), 3);
    // One target per keyframe, exactly how a shape-key flap cycle is exported.
    const times = Array.from({ length: TARGETS + 1 }, (_, key) => key * 0.1);
    const weights = new Float32Array((TARGETS + 1) * TARGETS);
    for (let key = 1; key <= TARGETS; key++) weights[key * TARGETS + (key - 1)] = 1;

    const scene = buildViewerSceneFromDocument(createSceneDocument({
      materials: [{
        baseColorFactor: [1, 0, 0, 1],
        metallicFactor: 0,
        roughnessFactor: 1,
        emissiveFactor: [0, 0, 0],
      }],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        {
          bytes: bytes(new Uint16Array([0, 1, 2, 0, 2, 3])),
          componentType: 5123,
          components: 1,
          count: 6,
        },
        ...Array.from({ length: TARGETS }, () => offScreen),
        accessor(new Float32Array(times), 1),
        accessor(weights, TARGETS),
      ],
      meshes: [{
        primitives: [{
          attributes: { POSITION: 0 },
          indices: 1,
          material: 0,
          targets: Array.from({ length: TARGETS }, (_, i) => ({ POSITION: 2 + i })),
        }],
        weights: new Array(TARGETS).fill(0),
      }],
      nodes: [{
        name: 'Flap',
        translation: [0, 0, 0],
        rotation: [0, 0, 0, 1],
        scale: [1, 1, 1],
        mesh: 0,
      }],
      rootNodes: [0],
      animations: [{
        name: 'Cycle',
        duration: times[times.length - 1],
        samplers: [{ input: 2 + TARGETS, output: 3 + TARGETS, interpolation: 'LINEAR' }],
        channels: [{ sampler: 0, node: 0, path: 'weights' }],
      }],
    }));

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.setScene(scene);
    viewer.showGrid = false;
    viewer.animation.playing = false;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 3;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;

    const sample = (time: number) => {
      viewer.seekAnimation(time);
      viewer._render();
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(32, 32, 1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba);
      return Array.from(rgba);
    };
    const rest = sample(0);
    const firstTarget = sample(0.1);
    const lastTarget = sample(times[TARGETS]);
    const backToRest = sample(0);
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { rest, firstTarget, lastTarget, backToRest, glError };
  });

  expect(samples.glError).toBe(0);
  // The rest pose covers the sampled pixel; any active target clears it.
  expect(samples.firstTarget).not.toEqual(samples.rest);
  expect(samples.lastTarget).toEqual(samples.firstTarget);
  expect(samples.backToRest).toEqual(samples.rest);
});

test('preview blends more than four morph targets at once', async ({ page }) => {
  await page.goto('/index.html');
  const samples = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number) => ({
      bytes: bytes(values), componentType: 5126, components, count: values.length / components,
    });
    // Six targets that cancel out: the first four push the quad up by 1, the
    // last two pull it down by 2. Blending all six leaves the quad centred,
    // while blending only the four strongest sweeps it off screen.
    const shift = (dy: number) => accessor(new Float32Array(Array.from(
      { length: 12 }, (_, i) => (i % 3 === 1 ? dy : 0),
    )), 3);
    const deltas = [shift(1), shift(1), shift(1), shift(1), shift(-2), shift(-2)];

    const scene = buildViewerSceneFromDocument(createSceneDocument({
      materials: [{
        baseColorFactor: [1, 0, 0, 1],
        metallicFactor: 0,
        roughnessFactor: 1,
        emissiveFactor: [0, 0, 0],
      }],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        {
          bytes: bytes(new Uint16Array([0, 1, 2, 0, 2, 3])),
          componentType: 5123,
          components: 1,
          count: 6,
        },
        ...deltas,
      ],
      meshes: [{
        primitives: [{
          attributes: { POSITION: 0 },
          indices: 1,
          material: 0,
          targets: deltas.map((_, i) => ({ POSITION: 2 + i })),
        }],
        weights: new Array(deltas.length).fill(0),
      }],
      nodes: [{
        name: 'Blend',
        translation: [0, 0, 0],
        rotation: [0, 0, 0, 1],
        scale: [1, 1, 1],
        mesh: 0,
      }],
      rootNodes: [0],
    }));

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.setScene(scene);
    viewer.showGrid = false;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 3;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;

    const sample = (weights: number[]) => {
      scene.nodes[0].weights.set(weights);
      viewer._render();
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(32, 32, 1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba);
      return Array.from(rgba);
    };
    const rest = sample([0, 0, 0, 0, 0, 0]);
    const allSix = sample([1, 1, 1, 1, 1, 1]);
    const firstFour = sample([1, 1, 1, 1, 0, 0]);
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { rest, allSix, firstFour, glError };
  });

  expect(samples.glError).toBe(0);
  // All six cancel back to the rest pose; the up-shifts alone clear the pixel.
  expect(samples.allSix).toEqual(samples.rest);
  expect(samples.firstFour).not.toEqual(samples.rest);
});

test('3D preview opens a transformed skinned glTF scene', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles([
    path.join(repoRoot, 'testdata', 'CesiumMan', 'glTF', 'CesiumMan.gltf'),
    path.join(repoRoot, 'testdata', 'CesiumMan', 'glTF', 'CesiumMan0.bin'),
    path.join(repoRoot, 'testdata', 'CesiumMan', 'glTF', 'CesiumMan.jpg'),
  ]);

  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#viewer-animation')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
});

test('converter reads a CR-delimited binary PLY header', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'delim_test.ply'),
  );

  await expect(page.locator('#console')).toContainText('Successfully parsed delim_test.ply');
  await expect(page.locator('#console')).not.toContainText('PLY header must be valid UTF-8/ASCII');
  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Skipped primitive');
});

test('converter previews OBJ meshes with reverse winding', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'test_nm_seq_100.obj'),
  );

  await expect(page.locator('#console')).toContainText('Successfully parsed test_nm_seq_100.obj');
  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
  await expect(page.locator('#console')).not.toContainText('Skipped primitive');
});

test('converter preserves OBJ material groups for preview', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles([
    path.join(repoRoot, 'testdata', 'mat_test.obj'),
    path.join(repoRoot, 'testdata', 'mat_test.mtl'),
  ]);

  await expect(page.locator('#mesh-count')).toHaveText('7');
  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).toContainText(
    'OBJ texture black.png ignored for mat4: mesh has no texture coordinates',
  );
  await expect(page.locator('#console')).not.toContainText('Skipped primitive');
  await expect(page.locator('#console')).not.toContainText('Preview failed');
});

test('converter applies a selected OBJ map_Kd texture', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const texture = await readFile(path.join(repoRoot, 'testdata', 'Fox', 'glTF', 'Texture.png'));
  const obj = Buffer.from([
    'mtllib textured.mtl',
    'v 0 0 0',
    'v 1 0 0',
    'v 0 1 0',
    'vt 0 0',
    'vt 1 0',
    'vt 0 1',
    'usemtl textured',
    'f 1/1 2/2 3/3',
  ].join('\n'));
  const mtl = Buffer.from([
    'newmtl textured',
    'Kd 1 1 1',
    'map_Kd black.png',
  ].join('\n'));
  await page.locator('#file-input').setInputFiles([
    { name: 'textured.obj', mimeType: 'text/plain', buffer: obj },
    { name: 'textured.mtl', mimeType: 'text/plain', buffer: mtl },
    { name: 'black.png', mimeType: 'image/png', buffer: texture },
  ]);

  await expect(page.locator('#viewer-section')).toBeVisible();
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('OBJ texture not selected: black.png');
  await expect(page.locator('#console')).not.toContainText('OBJ texture black.png ignored');
  await expect(page.locator('#console')).not.toContainText('Failed to decode OBJ texture black.png');
});

/**
 * A normal map must reach the surface on a centimetre-sized model.
 *
 * The preview has no TANGENT attribute, so the tangent frame comes from
 * screen-space derivatives, whose magnitude is world units per pixel. Judging
 * that frame by an absolute threshold makes normal mapping vanish on small
 * models while leaving large ones intact — silently, and only in the shading.
 * Rendering the same quad with and without the map is what exposes it.
 */
test('normal maps shade a model far smaller than one unit', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  const shot = async (name: string, gltf: string) => {
    await page.locator('#file-input').setInputFiles({
      name,
      mimeType: 'model/gltf+json',
      buffer: Buffer.from(gltf),
    });
    await expect(page.locator('#console')).toContainText(`Successfully parsed ${name}`);
    await expect(page.locator('#console')).toContainText('Preview ready');
    const image = await page.locator('#viewer-canvas').screenshot();
    await page.locator('#clear-file').click();
    return image.toString('base64');
  };

  const mapped = await shot('normal-mapped.gltf', normalMappedQuad({ normalMap: true }));
  const flat = await shot('flat.gltf', normalMappedQuad({ normalMap: false }));

  // Both frames are decoded in the page: the screenshots are PNGs, and the
  // browser is the only PNG decoder this suite has.
  const difference = await page.evaluate(async ([a, b]) => {
    const decode = async (base64: string) => {
      const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
      const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
      const context = canvas.getContext('2d')!;
      context.drawImage(bitmap, 0, 0);
      return context.getImageData(0, 0, bitmap.width, bitmap.height).data;
    };
    const [left, right] = await Promise.all([decode(a), decode(b)]);
    if (left.length !== right.length) return { sameSize: false, meanAbsolute: 0 };
    let total = 0;
    for (let index = 0; index < left.length; index += 4) {
      total += Math.abs(left[index] - right[index])
        + Math.abs(left[index + 1] - right[index + 1])
        + Math.abs(left[index + 2] - right[index + 2]);
    }
    let changed = 0;
    let peak = 0;
    for (let index = 0; index < left.length; index += 4) {
      const delta = Math.max(
        Math.abs(left[index] - right[index]),
        Math.abs(left[index + 1] - right[index + 1]),
        Math.abs(left[index + 2] - right[index + 2]),
      );
      if (delta > 8) changed += 1;
      peak = Math.max(peak, delta);
    }
    return { sameSize: true, meanAbsolute: total / (left.length / 4) / 3, changedFraction: changed / (left.length / 4), peak };
  }, [mapped, flat]);

  expect(difference.sameSize).toBe(true);
  // Losing the tangent frame makes the two frames identical, so the gate only
  // has to separate "the map shades the surface" from "nothing happened"; the
  // measured difference on a working build is several times these bounds.
  expect(difference.meanAbsolute).toBeGreaterThan(2);
  expect(difference.changedFraction).toBeGreaterThan(0.05);
});

/**
 * The Khronos material-extension comparisons open and shade.
 *
 * The synthetic fixtures elsewhere in this file pin one behaviour each; these
 * are the reference assets for the four extensions the preview grew, authored
 * to make the extension's effect the visible difference between rows. Loading
 * them is the check that the shading path holds up on real content rather than
 * on quads built to suit it.
 */
const MATERIAL_COMPARISONS = {
  CompareClearcoat: 'KHR_materials_clearcoat',
  CompareIor: 'KHR_materials_ior',
  CompareSpecular: 'KHR_materials_specular',
  CompareEmissiveStrength: 'KHR_materials_emissive_strength',
};

for (const [model, extension] of Object.entries(MATERIAL_COMPARISONS)) {
  test(`preview opens ${model}`, async ({ page }) => {
    await page.goto('/index.html');
    await waitForConverterReady(page);
    await page.locator('#file-input').setInputFiles(
      path.join(repoRoot, 'testdata', 'KhronosSampleModels', model, 'glTF_Binary', `${model}.glb`),
    );

    await expect(page.locator('#console')).toContainText('Preview ready');
    await expect(page.locator('#console')).not.toContainText('Preview failed');
    await expect(page.locator('#console')).not.toContainText('Skipped primitive');
    // Named rather than blanket: CompareIor also carries transmission and
    // volume, which the preview really does ignore and says so honestly. The
    // claim here is only about the extension the model exists to compare.
    await expect(page.locator('#console')).not.toContainText(`ignored: ${extension}`);
    await expect(page.locator('#console')).not.toContainText(`, ${extension}`);
    // The frame must not be a flat backdrop: something was shaded into it.
    // Read back through a screenshot, because the viewer's context does not
    // preserve its drawing buffer and reads back blank between frames.
    const shot = (await page.locator('#viewer-canvas').screenshot()).toString('base64');
    const distinct = await page.evaluate(async (base64: string) => {
      const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
      const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
      const context = canvas.getContext('2d')!;
      context.drawImage(bitmap, 0, 0);
      const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
      const seen = new Set<number>();
      for (let index = 0; index < data.length; index += 4) {
        seen.add((data[index] >> 3 << 10) | (data[index + 1] >> 3 << 5) | (data[index + 2] >> 3));
      }
      return seen.size;
    }, shot);
    expect(distinct).toBeGreaterThan(8);
  });
}

/**
 * KHR_texture_transform reaches slots other than base color.
 *
 * The reader has always handed the transform over for every textureInfo, and
 * the scene model has always carried it, but the shader read it on base color
 * alone: nine slots silently sampled untransformed UVs. Emissive is the slot
 * under test because it is additive, so the frame's colour is the sampled
 * texel rather than a lighting result.
 */
test('the texture transform reaches slots other than base color', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  const shot = async (name: string, gltf: string) => {
    await page.locator('#file-input').setInputFiles({
      name,
      mimeType: 'model/gltf+json',
      buffer: Buffer.from(gltf),
    });
    await expect(page.locator('#console')).toContainText(`Successfully parsed ${name}`);
    await expect(page.locator('#console')).toContainText('Preview ready');
    const image = await page.locator('#viewer-canvas').screenshot();
    await page.locator('#clear-file').click();
    return image.toString('base64');
  };

  const red = await shot('emissive-left.gltf', emissiveTransformQuad({ offset: 0 }));
  const green = await shot('emissive-right.gltf', emissiveTransformQuad({ offset: 0.5 }));

  const measure = await page.evaluate(async ([a, b]) => {
    const decode = async (base64: string) => {
      const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
      const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
      const context = canvas.getContext('2d')!;
      context.drawImage(bitmap, 0, 0);
      return context.getImageData(0, 0, bitmap.width, bitmap.height).data;
    };
    // The backdrop fills most of the frame, so the emitting quad is measured
    // over the pixels where one channel actually dominates.
    const dominance = (pixels: Uint8ClampedArray) => {
      let redPixels = 0;
      let greenPixels = 0;
      for (let index = 0; index < pixels.length; index += 4) {
        const [r, g, blue] = [pixels[index], pixels[index + 1], pixels[index + 2]];
        if (r > g + 40 && r > blue + 40) redPixels += 1;
        if (g > r + 40 && g > blue + 40) greenPixels += 1;
      }
      const total = pixels.length / 4;
      return { red: redPixels / total, green: greenPixels / total };
    };
    const [left, right] = await Promise.all([decode(a), decode(b)]);
    let identical = left.length === right.length;
    for (let index = 0; identical && index < left.length; index += 1) {
      if (left[index] !== right[index]) identical = false;
    }
    return { left: dominance(left), right: dominance(right), identical };
  }, [red, green]);

  // Ignoring the transform renders both fixtures as the same half-and-half
  // frame, which fails all three of these at once.
  expect(measure.identical).toBe(false);
  expect(measure.left.red).toBeGreaterThan(measure.left.green * 4 + 0.02);
  expect(measure.right.green).toBeGreaterThan(measure.right.red * 4 + 0.02);
});

/**
 * A texture slot samples the UV set its material names, not always the first.
 *
 * Both routes to the second set are checked, because they fail separately: the
 * textureInfo's own `texCoord`, and `KHR_texture_transform.texCoord`, which
 * replaces it. The latter is the fallback form the sample assets use — the
 * textureInfo names the set an unaware viewer reads, so a viewer that honours
 * the extension but drops its `texCoord` renders exactly the unaware frame.
 */
test('a texture slot reads the UV set its material names', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  const shot = async (name: string, gltf: string) => {
    await page.locator('#file-input').setInputFiles({
      name,
      mimeType: 'model/gltf+json',
      buffer: Buffer.from(gltf),
    });
    await expect(page.locator('#console')).toContainText(`Successfully parsed ${name}`);
    await expect(page.locator('#console')).toContainText('Preview ready');
    const image = await page.locator('#viewer-canvas').screenshot();
    await page.locator('#clear-file').click();
    return image.toString('base64');
  };

  const frames = [
    await shot('uv0.gltf', multiUvEmissiveQuad({ texCoord: 0 })),
    await shot('uv1.gltf', multiUvEmissiveQuad({ texCoord: 1 })),
    await shot('uv1-transform.gltf', multiUvEmissiveQuad({ texCoord: 0, transformTexCoord: 1 })),
  ];

  const measured = await page.evaluate(async (shots: string[]) => {
    const decode = async (base64: string) => {
      const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
      const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
      const context = canvas.getContext('2d')!;
      context.drawImage(bitmap, 0, 0);
      return context.getImageData(0, 0, bitmap.width, bitmap.height).data;
    };
    // The backdrop fills most of the frame, so the emitting quad is measured
    // over the pixels where one channel actually dominates.
    const dominance = (pixels: Uint8ClampedArray) => {
      let redPixels = 0;
      let greenPixels = 0;
      for (let index = 0; index < pixels.length; index += 4) {
        const [r, g, blue] = [pixels[index], pixels[index + 1], pixels[index + 2]];
        if (r > g + 40 && r > blue + 40) redPixels += 1;
        if (g > r + 40 && g > blue + 40) greenPixels += 1;
      }
      const total = pixels.length / 4;
      return { red: redPixels / total, green: greenPixels / total };
    };
    return Promise.all(shots.map(async (shot) => dominance(await decode(shot))));
  }, frames);

  const [uv0, uv1, uv1ViaTransform] = measured;
  expect(uv0.red).toBeGreaterThan(uv0.green * 4 + 0.02);
  expect(uv1.green).toBeGreaterThan(uv1.red * 4 + 0.02);
  expect(uv1ViaTransform.green).toBeGreaterThan(uv1ViaTransform.red * 4 + 0.02);
});

/**
 * STL and the standalone `.drc` container, out through the panel and back in.
 *
 * Written as a round trip rather than as two fixture loads because that is what
 * makes each half check the other: a writer and a reader that agree on the same
 * mistake still fail here, since the geometry has to survive as the same twelve
 * triangles the source GLB carried.
 */
for (const target of [
  {
    format: 'stl',
    // STL unshares every vertex, and the source cube shares them across faces.
    vertices: 36,
    check: (bytes: Buffer) => {
      expect(bytes.length).toBe(84 + 12 * 50);
      expect(bytes.readUInt32LE(80)).toBe(12);
      // A binary file whose header begins with the ASCII keyword is the one
      // ambiguity the format has, and the writer must not create it.
      expect(bytes.subarray(0, 5).toString('binary')).not.toBe('solid');
    },
  },
  {
    format: 'drc',
    vertices: 24,
    check: (bytes: Buffer) => {
      expect(bytes.subarray(0, 5).toString('binary')).toBe('DRACO');
      // Compression is the point: the payload is far under the 24 float triples
      // and 36 indices it stands for.
      expect(bytes.length).toBeLessThan(24 * 12);
    },
  },
]) {
  test(`${target.format.toUpperCase()} survives a round trip through the export panel`, async ({ page }) => {
    await page.goto('/index.html');
    await waitForConverterReady(page);
    await expect(page.locator('#console')).toContainText(`${target.format} v`);

    await page.locator('#file-input').setInputFiles(
      path.join(repoRoot, 'testdata', 'Box', 'glTF_Binary', 'Box.glb'),
    );
    await expect(page.locator('#console')).toContainText('Preview ready');

    await page.locator(`[data-choice-for="export-format"] [data-value="${target.format}"]`).click();
    const downloadPromise = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    const download = await downloadPromise;
    expect(download.suggestedFilename()).toBe(`export.${target.format}`);
    const downloadedPath = await download.path();
    expect(downloadedPath).not.toBeNull();
    const bytes = await readFile(downloadedPath!);
    target.check(bytes);

    const name = `roundtrip.${target.format}`;
    await page.locator('#file-input').setInputFiles({
      name,
      mimeType: 'application/octet-stream',
      buffer: bytes,
    });
    await expect(page.locator('#console')).toContainText(`Successfully parsed ${name}`);
    await expect(page.locator('#console')).toContainText('Preview ready');
    await expect(page.locator('#console')).not.toContainText('Preview failed');
    await expect(page.locator('#triangle-count')).toHaveText('12');
    await expect(page.locator('#vertex-count')).toHaveText(String(target.vertices));
  });
}

/**
 * A flattened export keeps the scene's placement.
 *
 * OBJ, PLY, STL and `.drc` have nowhere to put a node hierarchy, so the
 * transforms have to be baked into the coordinates. They were not: every node
 * was written in its mesh's own space, so a two-object scene came out with both
 * objects stacked on the origin — the sphere ended up inside the cube, and the
 * only visible symptom was that the second object had vanished.
 */
test('a flattened export keeps each node where the scene put it', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles([
    path.join(repoRoot, 'testdata', 'two_objects_inverse_materials.gltf'),
    path.join(repoRoot, 'testdata', 'two_objects_inverse_materials.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');

  await page.locator('[data-choice-for="export-format"] [data-value="stl"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const bytes = await readFile((await (await downloadPromise).path())!);

  // Both objects span z in [-1, 1] in their own space; the scene translates the
  // sphere to z = -2.818, so the placed scene reaches -3.818 and the unplaced
  // one stops at -1.
  const triangles = bytes.readUInt32LE(80);
  expect(triangles).toBe(92);
  let lowest = Infinity;
  let highest = -Infinity;
  for (let triangle = 0; triangle < triangles; triangle += 1) {
    for (let corner = 0; corner < 3; corner += 1) {
      const z = bytes.readFloatLE(84 + triangle * 50 + 12 + corner * 12 + 8);
      lowest = Math.min(lowest, z);
      highest = Math.max(highest, z);
    }
  }
  expect(lowest).toBeLessThan(-3.5);
  expect(lowest).toBeGreaterThan(-4);
  expect(highest).toBeCloseTo(1, 3);
});

/**
 * A PLY vertex list with no faces is a point cloud, not an empty mesh.
 *
 * The mesh coder used to write only its header for this input, so exporting a
 * scan to `.drc` succeeded but threw all four points away. Read the downloaded
 * stream back through the app and check the point cloud survived.
 */
test('an ordinary point cloud survives a .drc export', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles({
    name: 'point-cloud.ply',
    mimeType: 'application/octet-stream',
    buffer: await readFile(path.join(repoRoot, 'testdata', 'point_cloud_test_pos.ply')),
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed point-cloud.ply');
  await expect(page.locator('#console')).toContainText('Preview ready');

  const geometry = () => page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const mesh = state.currentMeshData?.meshes?.[0];
    return {
      points: (mesh?.positions?.length ?? 0) / 3,
      indices: mesh?.indices?.length ?? 0,
    };
  });
  await expect.poll(geometry).toEqual({ points: 4, indices: 0 });

  await page.locator('[data-choice-for="export-format"] [data-value="drc"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const payload = await readFile((await (await downloadPromise).path())!);

  await page.locator('#file-input').setInputFiles({
    name: 'point-cloud.drc',
    mimeType: 'application/octet-stream',
    buffer: payload,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed point-cloud.drc');
  await expect.poll(geometry).toEqual({ points: 4, indices: 0 });
});

/**
 * `.drc` in, `.drc` out, twice: every channel has to make the whole loop.
 *
 * Import and export are separate code paths that meet only here, and a channel
 * dropped by either looks the same from outside. Two full turns rather than
 * one, because a channel can survive being written once and still be lost by
 * the reader that takes it back in.
 */
test('a .drc round trip keeps every attribute the flat mesh carries', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  const exportToDrc = async () => {
    await page.locator('[data-choice-for="export-format"] [data-value="drc"]').click();
    const downloadPromise = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    return readFile((await (await downloadPromise).path())!);
  };
  const channels = () => page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const mesh = state.currentMeshData?.meshes?.[0];
    const corners = (values: ArrayLike<number> | null | undefined, stride: number) => {
      const rows = Array.from({ length: (values?.length ?? 0) / stride }, (_, index) =>
        Array.from({ length: stride }, (_, part) => values![index * stride + part]));
      // Draco renumbers points, so each channel is compared as a set of
      // corners rather than in the order it happens to come back in.
      return rows.map((row) => row.map((value) => Math.round(value * 100) / 100).join(',')).sort();
    };
    return {
      positions: corners(mesh?.positions, 3),
      normals: corners(mesh?.normals, 3),
      uvs: corners(mesh?.uvs, 2),
      colors: corners(mesh?.colors, 4),
    };
  });

  await page.locator('#file-input').setInputFiles({
    name: 'attributed.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(attributedTriangle()),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  let previous = null;
  for (const turn of [1, 2]) {
    const payload = await exportToDrc();
    await page.locator('#file-input').setInputFiles({
      name: `turn-${turn}.drc`,
      mimeType: 'application/octet-stream',
      buffer: payload,
    });
    await expect(page.locator('#console')).toContainText(`Successfully parsed turn-${turn}.drc`);
    const current = await channels();

    expect(current.positions).toEqual(['0,0,0', '0.5,1,0', '1,0,0']);
    expect(current.normals).toEqual(['0,0,1', '0,1,0', '1,0,0']);
    expect(current.uvs).toEqual(['0,0', '0.5,1', '1,0']);
    expect(current.colors).toEqual(['0,0,255,255', '0,255,0,255', '255,0,0,255']);
    // The second turn must not drift from the first: quantization is applied
    // again each time, and a channel that keeps moving is being requantized
    // against a bound that shifts.
    if (previous) expect(current).toEqual(previous);
    previous = current;
  }
});

/**
 * Every source reaches every target.
 *
 * The gaps were not visible one conversion at a time: JSON glTF was refused
 * from every source including glTF itself, because the only route to it needed
 * an uncompressed `.gltf` and the Draco box is ticked by default. Walking the
 * whole matrix is what makes a missing cell obvious, and what keeps one from
 * reappearing when a route is added.
 *
 * The glTF outputs go through Khronos's own validator rather than a shape
 * check: this suite writes them, so nothing here is entitled to decide what
 * valid means.
 */
test('every source format converts to every target format', async ({ page }) => {
  // The heaviest test in the suite by a wide margin: seven sources times seven
  // targets is 49 exports, plus two to write the STL and FBX sources, plus a
  // glTF-validator pass on the 14 glTF and GLB results -- all inside one test's
  // budget. 180s was enough until it was not: it timed out on a runner where
  // the whole suite took 8.6 minutes, and the same commit passed on a rerun
  // where the suite took 5.9. Nothing hung -- the budget was simply close
  // enough to the runner's spread to land on the wrong side of it.
  test.setTimeout(300000);
  await page.goto('/index.html');
  await waitForConverterReady(page);

  const load = async (name: string, buffer: Buffer, companions: string[] = []) => {
    await page.locator('#file-input').setInputFiles([
      { name, mimeType: 'application/octet-stream', buffer },
      ...await Promise.all(companions.map(async (file) => ({
        name: path.basename(file),
        mimeType: 'application/octet-stream',
        buffer: await readFile(file),
      }))),
    ]);
    await expect(page.locator('#console')).toContainText(`Successfully parsed ${name}`);
  };
  // What the page said, kept so a download that never arrives can be explained
  // rather than merely reported. This test has failed on CI twice with nothing
  // but "waiting for event download", and it reproduces nowhere else: not on
  // Windows, not in a Linux container with optimized wasm, and not across the
  // full suite at one worker on a two-CPU quota. So the next failure has to
  // carry its own evidence.
  // The last link in the chain the page controls. The app reports the export
  // complete and the stats card carries the right byte count, so the bytes are
  // made; what is not known is whether the anchor click reaches the browser.
  // Recorded here so the failure can say which side lost it.
  await page.evaluate(() => {
    const clicks: string[] = [];
    (window as unknown as { __downloadClicks: string[] }).__downloadClicks = clicks;
    const original = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function patched(this: HTMLAnchorElement) {
      if (this.download) {
        clicks.push(`${this.download} <- ${this.href.slice(0, 12)} in=${this.isConnected}`);
      }
      return original.call(this);
    };
  });

  const pageLog: string[] = [];
  page.on('console', (message) => pageLog.push(`[${message.type()}] ${message.text()}`));
  page.on('pageerror', (error) => pageLog.push(`[pageerror] ${error.message}`));
  let downloadsSeen = 0;
  page.on('download', () => { downloadsSeen += 1; });

  const exportAs = async (format: string) => {
    await page.locator(`[data-choice-for="export-format"] [data-value="${format}"]`).click();
    // Bounded rather than left to the test's own timeout: every export in this
    // matrix takes well under a second, so thirty is already a hang, and
    // spending the rest of the budget on it buys a less specific error.
    const download = page.waitForEvent('download', { timeout: 30_000 });
    await page.locator('#export-btn').click();
    let file;
    try {
      file = await download;
    } catch {
      const panel = await page.locator('#console').innerText().catch(() => '(unreadable)');
      // What the app thinks it produced. displayExportStats runs before the
      // "Export complete!" line, so this card is filled by the time the wait
      // expires -- and it separates the two remaining explanations: bytes that
      // differ on the runner, or the right bytes that never became a download.
      const stats = await page
        .locator('#export-stats')
        .innerText()
        .catch(() => '(unreadable)');
      const clicks: string[] = await page
        .evaluate(() => (window as unknown as { __downloadClicks: string[] }).__downloadClicks ?? [])
        .catch(() => ['(unreadable)']);
      // Chromium refuses a programmatic download when the page has no transient
      // user activation, and treats it as an automatic one -- allowed once per
      // page, blocked after. `a.click()` runs after `await runExport(...)`, so
      // whether the activation from the export button survives that await is a
      // property of how long the export took, which is a property of the
      // machine. That is the shape of a failure that is deterministic on one
      // runner and absent on every faster one, so it is worth knowing rather
      // than guessing at.
      const activation = await page.evaluate(() => ({
        active: navigator.userActivation?.isActive ?? null,
        hasBeenActive: navigator.userActivation?.hasBeenActive ?? null,
      })).catch(() => ({ active: 'unreadable', hasBeenActive: 'unreadable' }));
      throw new Error(
        `no download for "${format}" within 30s after ${downloadsSeen} successful ones\n`
        + `user activation at failure: ${JSON.stringify(activation)}\n`
        + `--- export stats card ---\n${stats}\n`
        + `--- anchor clicks (last 5 of ${clicks.length}) ---\n${clicks.slice(-5).join('\n')}\n`
        + `--- #console panel ---\n${panel.slice(-2000)}\n`
        + `--- browser console (last 40) ---\n${pageLog.slice(-40).join('\n')}`,
      );
    }
    const bytes = await readFile((await file.path())!);
    // Released rather than left for the context to collect. This test takes 51
    // downloads and the failure has been the 41st every time, on the runner
    // only, with user activation still live -- which is the shape of a resource
    // running out rather than of a conversion going wrong.
    await file.delete();
    return bytes;
  };

  const testdata = (...parts: string[]) => path.join(repoRoot, 'testdata', ...parts);
  const sources: { name: string; buffer: Buffer; companions?: string[] }[] = [
    { name: 'matrix.gltf', buffer: Buffer.from(attributedTriangle()) },
    { name: 'matrix.glb', buffer: await readFile(testdata('Box', 'glTF_Binary', 'Box.glb')) },
    {
      name: 'mat_test.obj',
      buffer: await readFile(testdata('mat_test.obj')),
      companions: [testdata('mat_test.mtl')],
    },
    // cube_att.ply is checked in and carries the two-list face element -- a
    // `texcoord` list next to `vertex_indices` -- which is the case the reader's
    // index-list selection exists for. The decoded `.drc.ply` used here first is
    // an artifact of decoding, matched by `*.drc.ply` in .gitignore, so it exists
    // on the machine that produced it and nowhere else.
    { name: 'matrix.ply', buffer: await readFile(testdata('cube_att.ply')) },
    { name: 'matrix.drc', buffer: await readFile(testdata('cube_att.obj.edgebreaker.cl10.2.2.drc')) },
  ];

  // STL and FBX have no checked-in fixture, so the suite writes its own — which
  // also makes them round trips rather than merely readable files.
  await load('matrix.glb', sources[1].buffer);
  console.log('matrix: writing the stl source ...');
  sources.push({ name: 'matrix.stl', buffer: await exportAs('stl') });
  console.log('matrix: writing the fbx source ...');
  sources.push({ name: 'matrix.fbx', buffer: await exportAs('fbx') });

  const { validateBytes } = await import('gltf-validator');
  for (const source of sources) {
    // Reloaded between sources because the browser, not the page, stops
    // delivering downloads after several dozen of them. The evidence is that
    // the page does everything: the console reports the export complete, the
    // stats card carries the right byte count, and the recorded anchor click
    // shows the right filename against a blob URL with the anchor in the
    // document -- and no download event arrives.
    //
    // Chromium's DownloadRequestLimiter is per tab, holds no timer, and its
    // state is reset by navigation, so a reload clears it whichever count
    // tripped. The exact trigger is not pinned down: the documented ceiling is
    // kMaxDownloadsAtOnce = 50 and one run did fail on the 51st, but the
    // others failed on the 41st, which that constant does not explain. What
    // the reload does is bound each page load to seven downloads, an order
    // below anything observed to fail.
    //
    // It is not a workaround for a converter bug. Forty downloads without a
    // navigation is not something a user reaches; the matrix is what makes
    // this test do it.
    await page.reload();
    await waitForConverterReady(page);
    await load(source.name, source.buffer, source.companions);
    for (const target of ['glb', 'gltf', 'obj', 'ply', 'stl', 'drc', 'fbx']) {
      // Printed before the export, not after, so a hang names the pair it hung
      // on: the whole matrix shares one test timeout, and without this the
      // failure reads only as "waiting for event download" with no way to tell
      // one stuck conversion from forty-nine slow ones.
      console.log(`matrix: ${source.name} -> ${target} ...`);
      const startedAt = Date.now();
      const bytes = await exportAs(target);
      console.log(`matrix: ${source.name} -> ${target} ${bytes.length}B in ${Date.now() - startedAt}ms`);
      expect(bytes.length, `${source.name} -> ${target} produced nothing`).toBeGreaterThan(0);
      if (target !== 'glb' && target !== 'gltf') continue;
      const report = await validateBytes(new Uint8Array(bytes));
      expect(
        report.issues.numErrors,
        `${source.name} -> ${target}: ${JSON.stringify(report.issues.messages)}`,
      ).toBe(0);
    }
  }
});

/**
 * The formats that arrive as a bare mesh list can reach glTF.
 *
 * They could reach every target except the one most conversions are for: the
 * glTF routes re-serialize a source document, and a mesh list is not one, so
 * OBJ, PLY, STL and `.drc` were refused outright. Building the portable
 * document first puts them on the writer FBX already uses.
 */
test('a flat source exports to GLB with its attributes and materials', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  const exportGlb = async () => {
    await page.locator('[data-choice-for="export-format"] [data-value="glb"]').click();
    const downloadPromise = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    return readFile((await (await downloadPromise).path())!);
  };
  /** The GLB's JSON chunk, which is what states the attributes and materials. */
  const manifest = (glb: Buffer) => {
    expect(glb.subarray(0, 4).toString('binary')).toBe('glTF');
    return JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)).toString('utf8'));
  };

  // A vertex-coloured glTF has to survive the trip through the flat readers it
  // is not one of, so it goes out as .drc and comes back as a mesh list.
  await page.locator('#file-input').setInputFiles({
    name: 'attributed.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(attributedTriangle()),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');
  await page.locator('[data-choice-for="export-format"] [data-value="drc"]').click();
  const drcDownload = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const drc = await readFile((await (await drcDownload).path())!);
  await page.locator('#file-input').setInputFiles({
    name: 'flat.drc',
    mimeType: 'application/octet-stream',
    buffer: drc,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed flat.drc');

  const fromDrc = manifest(await exportGlb());
  const attributes = fromDrc.meshes[0].primitives[0].attributes;
  expect(Object.keys(attributes).sort()).toEqual(['COLOR_0', 'NORMAL', 'POSITION', 'TEXCOORD_0']);
  expect(fromDrc.nodes).toHaveLength(1);
  // Bounds are the writer's own, and glTF requires them on POSITION.
  expect(fromDrc.accessors[attributes.POSITION].min).toEqual([0, 0, 0]);

  // An OBJ carries a material library, and the colours in it belong in the GLB
  // rather than in a warning about what was lost.
  await page.locator('#file-input').setInputFiles([
    path.join(repoRoot, 'testdata', 'mat_test.obj'),
    path.join(repoRoot, 'testdata', 'mat_test.mtl'),
  ]);
  // The console keeps the first load's 'Preview ready', so only the file's own
  // line says this one has been read before the export is asked for.
  await expect(page.locator('#console')).toContainText('Successfully parsed mat_test.obj');
  const fromObj = manifest(await exportGlb());
  expect(fromObj.materials.length).toBeGreaterThan(0);
  // mat14's diffuse, straight out of the library, as an opaque base colour.
  const factors = fromObj.materials.map((material: any) => material.pbrMetallicRoughness?.baseColorFactor);
  expect(factors).toContainEqual([1, 0.34, 0.13, 1]);
  // OBJ states no metallic-roughness, and leaving glTF's defaults would render
  // every one of these as polished metal.
  expect(fromObj.materials.every((material: any) => material.pbrMetallicRoughness?.metallicFactor === 0)).toBe(true);
  expect(fromObj.meshes[0].primitives[0]).toHaveProperty('material');
});

/**
 * A `.drc` keeps the attributes nothing here understands.
 *
 * Draco puts no limit on how many attributes of a type a payload holds, and the
 * flat mesh the shell works in has one slot per named type and none for
 * generics. Those used to be decoded and dropped. They now travel whole —
 * type, component count, component type and id — and the writer puts them back
 * without anything in between having read their meaning.
 */
test('a .drc keeps a second UV set and a generic attribute through the app', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  // Built in the page, because only the module can produce a payload carrying
  // attributes the shell has no way to author.
  const source = await page.evaluate(async () => {
    const drc = await import('/pkg/drc.js' as string);
    await drc.default({ module_or_path: new URL('pkg/drc_bg.wasm', document.baseURI) });
    const written = drc.encode_draco({
      positions: [0, 0, 0, 1, 0, 0, 0.5, 1, 0],
      indices: [0, 1, 2],
      uvs: [0, 0, 1, 0, 0.5, 1],
      extras: [
        {
          type: 'TEX_COORD',
          components: 2,
          dataType: 'float32',
          uniqueId: 7,
          normalized: false,
          values: [0.25, 0.75, 0.5, 0.5, 0.125, 0.875],
        },
        {
          type: 'GENERIC',
          components: 4,
          dataType: 'uint8',
          uniqueId: 9,
          normalized: true,
          values: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
        },
      ],
    }, {});
    return Array.from(written.bytes as Uint8Array);
  });

  await page.locator('#file-input').setInputFiles({
    name: 'extras.drc',
    mimeType: 'application/octet-stream',
    buffer: Buffer.from(source),
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed extras.drc');
  // Carried is not understood, and the panel has to say which it is.
  await expect(page.locator('#scene-warning-list')).toContainText('nothing here interprets');

  await page.locator('[data-choice-for="export-format"] [data-value="drc"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const rewritten = await readFile((await (await downloadPromise).path())!);

  await page.locator('#file-input').setInputFiles({
    name: 'extras-again.drc',
    mimeType: 'application/octet-stream',
    buffer: rewritten,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed extras-again.drc');
  const extras = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    return (state.currentMeshData?.meshes?.[0]?.extras ?? []).map((extra: any) => ({
      ...extra,
      values: Array.from(extra.values as ArrayLike<number>),
    }));
  });

  expect(extras).toEqual([
    {
      type: 'TEX_COORD',
      components: 2,
      dataType: 'float32',
      uniqueId: 7,
      normalized: false,
      values: [0.25, 0.75, 0.5, 0.5, 0.125, 0.875],
    },
    {
      type: 'GENERIC',
      components: 4,
      dataType: 'uint8',
      uniqueId: 9,
      normalized: true,
      values: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    },
  ]);

  // glTF has a name for the second set and none for the generic, and the export
  // does exactly that much: TEXCOORD_1 is written, the generic is reported.
  await page.locator('[data-choice-for="export-format"] [data-value="glb"]').click();
  const glbDownload = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const glb = await readFile((await (await glbDownload).path())!);
  const manifest = JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)).toString('utf8'));
  expect(Object.keys(manifest.meshes[0].primitives[0].attributes)).toContain('TEXCOORD_1');
  await expect(page.locator('#scene-warning-list')).toContainText('glTF has no place for a GENERIC attribute');
});

/**
 * Vertex colours reach the formats that can hold them.
 *
 * They reached none of them. The glTF flattener never read `COLOR_0`, the
 * shape handed to the writers had no field for colours, and the merge step
 * dropped what did arrive — so a vertex-coloured model exported to PLY or
 * `.drc`, both of which carry colours natively, came out plain.
 */
test('vertex colours survive an export to PLY and to .drc', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles({
    name: 'vertex-colours.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(vertexColoredTriangle()),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  const exportTo = async (format: string) => {
    await page.locator(`[data-choice-for="export-format"] [data-value="${format}"]`).click();
    const downloadPromise = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    return readFile((await (await downloadPromise).path())!);
  };

  const ply = (await exportTo('ply')).toString('utf8');
  await expect(page.locator('#export-stats')).toBeVisible();
  await expect(page.locator('#stats-format')).toHaveText('PLY');
  await expect(page.locator('#stats-compression')).toHaveText('None');
  await expect(page.locator('#stats-file-size')).toHaveText(/\d/);
  await expect(page.locator('#stats-draco-details')).toBeHidden();
  expect(ply).toContain('property uchar red');
  // The corners, in the file's own order: opaque red, green, blue.
  const vertexLines = ply.split(/\r?\n/).slice(ply.split(/\r?\n/).indexOf('end_header') + 1, -2);
  expect(vertexLines[0]).toContain('255 0 0 255');
  expect(vertexLines[1]).toContain('0 255 0 255');
  expect(vertexLines[2]).toContain('0 0 255 255');

  // Draco renumbers points as it encodes, so the payload is checked for the
  // three colours rather than for their order.
  const drc = await exportTo('drc');
  await page.locator('#file-input').setInputFiles({
    name: 'colours.drc',
    mimeType: 'application/octet-stream',
    buffer: drc,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed colours.drc');
  const decoded = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    return Array.from(state.currentMeshData?.meshes?.[0]?.colors ?? []);
  });
  const corners = Array.from({ length: decoded.length / 4 }, (_, index) =>
    decoded.slice(index * 4, index * 4 + 4).join(','));
  expect(corners.sort()).toEqual(['0,0,255,255', '0,255,0,255', '255,0,0,255']);
});

/**
 * Nothing a previous file put on screen may survive the next one.
 *
 * Two readouts did. The scene figures — nodes, materials, skins — are written
 * only from a SceneDocument, and a format that has none left the last
 * document's numbers standing beside the new file's geometry. The compression
 * panel describes a file that was *written*, and stayed up over the file
 * opened after it, where its byte count read as a property of the new file.
 */
test('opening a file clears what the previous one reported', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'Box', 'glTF_Binary', 'Box.glb'),
  );
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#scene-node-stat')).toHaveText('2');

  // The glTF WASM writer returns the encoder's resolved choices for both
  // containers; the panel must show those choices rather than only the slider
  // value. JSON glTF goes through the same compressed GLB and must retain it.
  for (const format of ['glb', 'gltf']) {
    await page.locator(`[data-choice-for="export-format"] [data-value="${format}"]`).click();
    await expect(page.locator('#export-stats')).toBeHidden();
    const compressedDownload = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    await compressedDownload;
    await expect(page.locator('#export-stats')).toBeVisible();
    await expect(page.locator('#stats-method')).toHaveText('Edgebreaker');
    await expect(page.locator('#stats-prediction thead th')).toHaveText(['Attribute', 'Predictor', 'Transform']);
    await expect(page.locator('#stats-prediction tbody th').first()).toHaveText('POSITION');
    await expect(page.locator('#stats-prediction tbody tr').first().locator('th, td'))
      .toHaveText(['POSITION', 'Parallelogram', 'Wrap']);
    await expect(page.locator('#stats-draco-size')).toHaveText(/\d/);
    await expect(page.locator('#stats-file-size')).toHaveText(/\d/);
    await expect(page.locator('#stats-draco-size')).toHaveText(/\(\d+\.\d% of file\)/);
    await expect(page.locator('#stats-draco-savings')).toHaveText(/-?\d+\.\d%/);
  }

  await page.locator('[data-choice-for="export-format"] [data-value="fbx"]').click();
  await expect(page.locator('#fbx-options')).toBeVisible();
  await expect(page.locator('#use-fbx-compression')).toBeChecked();
  await expect(page.locator('#use-fbx-legacy')).not.toBeChecked();
  const compressedFbxDownload = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  await compressedFbxDownload;
  await expect(page.locator('#stats-compression')).toHaveText('FBX (zlib arrays)');
  await expect(page.locator('#stats-fbx-details')).toBeVisible();
  await expect(page.locator('#stats-fbx-method')).toHaveText('zlib');
  await expect(page.locator('#stats-fbx-arrays')).toHaveText(/\d+/);
  await expect(page.locator('#stats-fbx-stored')).toHaveText(/\d/);
  await expect(page.locator('#stats-fbx-raw')).toHaveText(/\d/);
  await expect(page.locator('#stats-fbx-savings')).toHaveText(/\d+\.\d%/);

  await page.locator('#use-fbx-legacy').check();
  await expect(page.locator('#export-stats')).toBeHidden();

  await page.locator('#position-bits').evaluate((input) => {
    const slider = input as HTMLInputElement;
    slider.value = String(Number(slider.value) - 1);
    slider.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await expect(page.locator('#export-stats')).toBeHidden();

  await page.locator('[data-choice-for="export-format"] [data-value="drc"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  const bytes = await readFile((await (await downloadPromise).path())!);
  await expect(page.locator('#export-stats')).toBeVisible();
  // Which method the encoder settled on is its decision, not the caller's, and
  // the panel used to have no way to name it.
  await expect(page.locator('#stats-method')).toHaveText('Edgebreaker');

  // A .drc carries geometry and nothing else: no nodes, no materials, and no
  // statement about how the file that produced it was written.
  await page.locator('#file-input').setInputFiles({
    name: 'stale.drc',
    mimeType: 'application/octet-stream',
    buffer: bytes,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed stale.drc');
  await expect(page.locator('#scene-node-stat')).toHaveText('—');
  await expect(page.locator('#scene-material-stat')).toHaveText('—');
  await expect(page.locator('#export-stats')).toBeHidden();
  // The geometry readout shares the row and must still be the new file's.
  await expect(page.locator('#triangle-count')).toHaveText('12');
});

/**
 * What the preview shows an FBX as, and what it exports it as, have to agree.
 *
 * FBX puts V's origin at the opposite end of the image from glTF. The writer
 * turns it, the document importer now turns it back — and the preview reads its
 * own way in, straight from the FBX reader, so it was showing every textured FBX
 * mirrored against the GLB this application makes from the same file. Compared
 * against the coordinates the model started with, so neither half is taken as
 * the reference.
 */
test('an FBX previews with the texture coordinates it exports', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles({
    name: 'uvs.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(attributedTriangle()),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  await page.locator('[data-choice-for="export-format"] [data-value="fbx"]').click();
  const download = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  await page.locator('#file-input').setInputFiles({
    name: 'uvs.fbx',
    mimeType: 'application/octet-stream',
    buffer: await readFile((await (await download).path())!),
  });
  await expect(page.locator('#console')).toHaveText(/Successfully parsed uvs\.fbx[\s\S]*Preview ready/);

  const uvs = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const read = (bytes: Uint8Array | undefined) => (bytes
      ? Array.from(new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4))
      : []);
    const primitive = state.viewer?.scene?.meshes?.[0]?.primitives?.[0];
    const document = state.currentSceneDocument;
    const accessor = document?.accessors?.[
      document.meshes[0].primitives[0].attributes.TEXCOORD_0
    ];
    return {
      preview: read(primitive?.attributes?.TEXCOORD_0?.bytes),
      exported: read(accessor?.bytes),
    };
  });

  // The fixture's own coordinates, both halves compared to them rather than to
  // each other: agreeing on the wrong answer is the failure this replaces.
  const expected = [0, 0, 1, 0, 0.5, 1];
  expect(uvs.exported.map((value) => Math.round(value * 1e4) / 1e4)).toEqual(expected);
  expect(uvs.preview.map((value) => Math.round(value * 1e4) / 1e4)).toEqual(expected);
});

/**
 * An FBX round trip comes back the size and the way up it went out.
 *
 * Both halves were wrong and neither showed on the corpus. `UnitScaleFactor` is
 * the number of centimetres in one FBX unit, so a file saying 1 is in
 * centimetres and one saying 100 is in metres; the importer applied a flat 0.01
 * and this workspace's writer emits 100, so everything written here came back a
 * hundredth of its size. And the six axis fields were ignored on import while
 * the writer described an orientation its geometry did not have, so the scene
 * came back turned over as well.
 *
 * Mixamo, Samba Dancing, `morph_test` and the Stanford bunny all state
 * centimetres and Y-up, which is why a constant and an ignored field looked
 * correct for years, and why honouring both moves none of them.
 */
test('an FBX round trip preserves the scene scale and orientation', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles([
    path.join(repoRoot, 'testdata', 'two_objects_inverse_materials.gltf'),
    path.join(repoRoot, 'testdata', 'two_objects_inverse_materials.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');

  const exportAs = async (format: string) => {
    await page.locator(`[data-choice-for="export-format"] [data-value="${format}"]`).click();
    const download = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    return readFile((await (await download).path())!);
  };
  await page.locator('#file-input').setInputFiles({
    name: 'scale.fbx',
    mimeType: 'application/octet-stream',
    buffer: await exportAs('fbx'),
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed scale.fbx');
  const glb = await exportAs('glb');
  const manifest = JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)).toString('utf8'));

  // The source cube spans -1..1 on every axis, so a scene that came back a
  // hundredth of its size fails on the extent alone.
  const bounds = manifest.accessors.filter((accessor: any) => accessor.min?.length === 3);
  expect(bounds.length).toBeGreaterThan(0);
  for (const accessor of bounds) {
    const extents = accessor.max.map((value: number, axis: number) => value - accessor.min[axis]);
    expect(Math.max(...extents)).toBeCloseTo(2, 2);
  }

  // And the placement comes back on the axis it left on. The sphere sits at
  // z = -2.818 in the source; the writer turns that into FBX's own axes and the
  // reader turns it back, which is only true if both agree on what the file
  // says its axes are.
  const placed = manifest.nodes
    .map((node: any) => node.matrix?.slice(12, 15) ?? node.translation)
    .filter((translation: number[] | undefined) => translation?.some((value) => Math.abs(value) > 1e-6));
  expect(placed).toHaveLength(1);
  expect(placed[0][0]).toBeCloseTo(0, 3);
  expect(placed[0][1]).toBeCloseTo(0, 3);
  expect(placed[0][2]).toBeCloseTo(-2.818, 2);
});

/**
 * The same for a source whose scene came from FBX.
 *
 * It had the same defect and a different cause: the FBX reader's flat meshes
 * are each in their own node's space, and the export read those rather than the
 * hierarchy that places them. Asserted as a shape rather than as coordinates —
 * the FBX round trip has its own opinions about units and axes, and this is
 * about placement, not about those.
 */
test('a flattened export from an FBX source keeps the scene apart', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles([
    path.join(repoRoot, 'testdata', 'two_objects_inverse_materials.gltf'),
    path.join(repoRoot, 'testdata', 'two_objects_inverse_materials.bin'),
  ]);
  await expect(page.locator('#console')).toContainText('Preview ready');

  const exportAs = async (format: string) => {
    await page.locator(`[data-choice-for="export-format"] [data-value="${format}"]`).click();
    const download = page.waitForEvent('download');
    await page.locator('#export-btn').click();
    return readFile((await (await download).path())!);
  };
  const fbx = await exportAs('fbx');
  await page.locator('#file-input').setInputFiles({
    name: 'two-objects.fbx',
    mimeType: 'application/octet-stream',
    buffer: fbx,
  });
  await expect(page.locator('#console')).toContainText('Successfully parsed two-objects.fbx');
  const stl = await exportAs('stl');

  const triangles = stl.readUInt32LE(80);
  expect(triangles).toBe(92);
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  for (let triangle = 0; triangle < triangles; triangle += 1) {
    for (let corner = 0; corner < 3; corner += 1) {
      for (let axis = 0; axis < 3; axis += 1) {
        const value = stl.readFloatLE(84 + triangle * 50 + 12 + corner * 12 + axis * 4);
        low[axis] = Math.min(low[axis], value);
        high[axis] = Math.max(high[axis], value);
      }
    }
  }
  // Both objects are about as wide as they are tall and both are centred on
  // their own origin, so stacking them makes the box square. The scene sets
  // them 1.4 diameters apart, which no unit or axis convention can disguise.
  const extents = high.map((value, axis) => value - low[axis]);
  expect(Math.max(...extents) / Math.min(...extents)).toBeGreaterThan(2);
});

/**
 * A file the decoder cannot read must be reported, not thrown.
 *
 * The Draco decoder trusts lengths the payload states, so a truncated one
 * reaches a Rust panic — and on wasm32 that is a trap with no unwinding behind
 * it. Without the shell catching it the page shows a bare RuntimeError and no
 * indication of which file caused it.
 */
test('a malformed .drc is reported rather than thrown', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const payload = Buffer.concat([
    Buffer.from('DRACO', 'binary'),
    Buffer.alloc(64, 0xab),
  ]);
  await page.locator('#file-input').setInputFiles({
    name: 'broken.drc',
    mimeType: 'application/octet-stream',
    buffer: payload,
  });
  await expect(page.locator('#console')).toContainText('Failed to parse file:');
  await expect(page.locator('#console')).not.toContainText('Preview ready');
});

/**
 * An export that costs something has to say so.
 *
 * Five of the six export routes used to compute warnings and drop them; the
 * flattening route did not even produce any. Exporting a scene-bearing glTF to
 * OBJ is the cheapest deterministic case: OBJ has nowhere to put materials,
 * textures or a hierarchy, and the user should not have to discover that by
 * opening the result.
 */
test('exporting a scene to a flat format says what it costs', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'Box', 'glTF_Binary', 'Box.glb'),
  );
  await expect(page.locator('#console')).toContainText('Preview ready');

  await page.locator('[data-choice-for="export-format"] [data-value="obj"]').click();
  const downloadPromise = page.waitForEvent('download');
  await page.locator('#export-btn').click();
  await downloadPromise;

  await expect(page.locator('#console')).toContainText('Export complete!');
  await expect(page.locator('#scene-warning-list')).toContainText('flattens the scene');
});

test('one surface program per set of texture slots, not per material', async ({ page }) => {
  await page.goto('/index.html');
  // A single program declaring every slot cannot survive the layered material
  // extensions: the slot list plus the frame's own samplers already needs more
  // than the sixteen texture units WebGL2 guarantees. So a program is built for
  // the slots one material actually binds, and materials that bind the same set
  // share it — including across scenes, which is what keeps the count bounded
  // by the vocabulary rather than by the asset.
  const observed = await page.evaluate(async (pngBytes) => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }, { hydrateSceneTextures }] =
      await Promise.all([
        import('/viewer.js' as string),
        import('/scene-document.js' as string),
        import('/scene-document-viewer.js' as string),
        import('/scene-document-textures.js' as string),
      ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });
    const quad = (material: number) => ({
      attributes: { POSITION: 0, NORMAL: 1, TEXCOORD_0: 2 },
      indices: 3,
      material,
    });

    // Four materials over three distinct slot sets: two bind base colour only,
    // one adds emissive, one binds nothing.
    const document_ = createSceneDocument({
      resources: [{ mimeType: 'image/png', bytes: new Uint8Array(pngBytes), name: 'map.png' }],
      textures: [{ resource: 0, sampler: {} }],
      materials: [
        { baseColorFactor: [1, 1, 1, 1], baseColorTexture: { texture: 0 } },
        { baseColorFactor: [0.5, 0.5, 0.5, 1], baseColorTexture: { texture: 0 } },
        {
          baseColorFactor: [1, 1, 1, 1],
          baseColorTexture: { texture: 0 },
          emissiveFactor: [1, 1, 1],
          emissiveTexture: { texture: 0 },
        },
        { baseColorFactor: [1, 0, 0, 1] },
      ],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]), 2),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{ primitives: [quad(0), quad(1), quad(2), quad(3)] }],
      nodes: [{ name: 'Quads', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 }],
      rootNodes: [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.showGrid = false;
    viewer.setScene(await hydrateSceneTextures(buildViewerSceneFromDocument(document_)));
    viewer._render();
    const afterFirst = viewer.surfacePrograms.size;
    // A second scene over the same slot sets must not link anything new.
    viewer.setScene(await hydrateSceneTextures(buildViewerSceneFromDocument(document_)));
    viewer._render();
    const afterSecond = viewer.surfacePrograms.size;
    const glError = viewer.gl.getError();

    // The program built for no slots declares no samplers at all; the one for
    // base colour declares exactly one.
    const sources = [[], ['BASE_COLOR']].map((slots) => {
      const source = viewer.surfacePrograms.get(slots);
      return { slots: source.slots.length, samplers: Object.keys(source.uniforms).filter((name) => (
        name === 'uBaseColor' || name === 'uEmissive'
      ) && source.uniforms[name] !== null).length };
    });

    viewer.dispose();
    canvas.remove();
    return { afterFirst, afterSecond, glError, sources };
  }, Array.from(solidColorPng()));

  expect(observed.glError).toBe(0);
  // Three slot sets over four materials, drawn twice.
  expect(observed.afterFirst).toBe(3);
  expect(observed.afterSecond).toBe(3);
  expect(observed.sources[0]).toEqual({ slots: 0, samplers: 0 });
  expect(observed.sources[1]).toEqual({ slots: 1, samplers: 1 });
});

test('the summary says what became of every extension the file declared', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  // Three fates in one file: a material layer glTF can carry back out, a scene
  // extension the same, and one nothing acts on. Each was reported somewhere
  // already - in a preview warning, a document warning, an export warning -
  // and the point of the section is that they are one answer about one file.
  await page.locator('#file-input').setInputFiles({
    name: 'mixed-extensions.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(JSON.stringify({
      asset: { version: '2.0' },
      extensionsUsed: ['KHR_materials_clearcoat', 'KHR_lights_punctual', 'KHR_materials_pbrSpecularGlossiness'],
      extensionsRequired: ['KHR_materials_pbrSpecularGlossiness'],
      extensions: {
        KHR_lights_punctual: { lights: [{ type: 'point', color: [1, 1, 1], intensity: 2 }] },
      },
      buffers: [{
        byteLength: 36,
        uri: 'data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA',
      }],
      bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 36 }],
      accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] }],
      materials: [{ extensions: { KHR_materials_clearcoat: { clearcoatFactor: 1 } } }],
      meshes: [{ primitives: [{ attributes: { POSITION: 0 }, material: 0 }] }],
      nodes: [{ mesh: 0 }, { extensions: { KHR_lights_punctual: { light: 0 } } }],
      scenes: [{ nodes: [0, 1] }],
      scene: 0,
    })),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  const lines = await page.locator('#scene-extension-reach li').allTextContents();
  expect(lines).toHaveLength(2);
  // Worst first, and the file's own "you may not skip this" carried through:
  // it is the difference between a poorer export and a wrong one.
  expect(lines[0]).toContain('KHR_materials_pbrSpecularGlossiness (required)');
  expect(lines[0]).toContain('not understood');
  // Un-understood is not the same as lost: the glTF route rewrites the asset
  // in place, so this JSON is copied out with everything around it.
  expect(lines[0]).toContain('copied unchanged into exported glTF');
  expect(lines[1]).toContain('KHR_materials_clearcoat');
  expect(lines[1]).toContain('KHR_lights_punctual');
  expect(lines[1]).toContain('OBJ, PLY and FBX cannot state it');
});

test('a file that declares no extensions gets no reach section', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles({
    name: 'plain.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(embeddedTriangle()),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');
  // "Nothing to report" about a plain glTF is noise, so the section is absent
  // rather than empty.
  await expect(page.locator('#scene-extension-reach')).toBeHidden();
});

test('KHR_materials_variants offers every choice and shows the one picked', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  // A variant is a choice about how to look at the scene, not a property of
  // it, so the document carries every alternative and no selection. The picker
  // is where the selection is made, and it must reach the frame.
  await page.locator('#file-input').setInputFiles({
    name: 'variants.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(JSON.stringify({
      asset: { version: '2.0' },
      extensionsUsed: ['KHR_materials_variants'],
      extensions: { KHR_materials_variants: { variants: [{ name: 'Ruby' }, { name: 'Emerald' }] } },
      buffers: [{
        byteLength: 36,
        uri: 'data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA',
      }],
      bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 36 }],
      accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] }],
      materials: [
        { name: 'Plain', emissiveFactor: [0, 0, 0] },
        { name: 'Ruby', emissiveFactor: [1, 0, 0] },
        { name: 'Emerald', emissiveFactor: [0, 1, 0] },
      ],
      meshes: [{
        primitives: [{
          attributes: { POSITION: 0 },
          material: 0,
          extensions: {
            KHR_materials_variants: {
              mappings: [{ material: 1, variants: [0] }, { material: 2, variants: [1] }],
            },
          },
        }],
      }],
      nodes: [{ mesh: 0 }],
      scenes: [{ nodes: [0] }],
      scene: 0,
    })),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  // Filled by the summary that renders the tree, in the same paint. Read off
  // the finished preview instead, the control appeared a paint after the tree
  // it sits above and pushed it down the moment a file with variants loaded.
  // Asserted by re-running the summary alone rather than by watching for
  // reflow: a small fixture parses and previews inside one frame, so the jump
  // is real but not always observable.
  const filledBySummary = await page.evaluate(async () => {
    const { renderSceneDocumentSummary } = await import('/app/scene-report.js' as string);
    const { state } = await import('/app/state.js' as string);
    document.querySelector('#viewer-variant')!.replaceChildren();
    renderSceneDocumentSummary(state.currentSceneDocument);
    return [...document.querySelectorAll('#viewer-variant option')].map((option) => option.textContent);
  });
  expect(filledBySummary).toEqual(['Ruby', 'Emerald']);

  // The picker names what the file offers, in the panel that lists what the
  // file contains, and draws its own list because a native select's popup is
  // drawn by the platform in the platform's palette.
  await expect(page.locator('#viewer-variant-picker')).toBeVisible();
  // Exactly what the file declares, and nothing else. There used to be a
  // leading entry of our own for "no variant" — the extension defines no such
  // thing, the primitive's `material` being the fallback for readers that
  // cannot follow it — and since a file usually writes that fallback as one of
  // the variants' own materials, the extra row drew the same image as the row
  // under it.
  expect(await page.locator('#viewer-variant option').allTextContents()).toEqual(['Ruby', 'Emerald']);
  // And one of them is in force from the start, rather than a state that is
  // none of them.
  await expect(page.locator('#viewer-variant-trigger')).toHaveText('Ruby');
  await expect(page.locator('#viewer-variant')).toHaveValue('0');
  await expect(page.locator('#viewer-variant-menu')).toBeHidden();

  const emissiveOf = async () => page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const scene = state.viewer.scene;
    const index = scene.meshes[0].primitives[0].materialIndex;
    return { index, emissive: [...(scene.materials[index]?.emissiveFactor ?? [])] };
  });

  const ruby = await emissiveOf();
  // Where the user had put the camera, and what was playing, before the switch.
  const viewBefore = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const viewer = state.viewer;
    viewer.camera.azimuth += 0.7;
    viewer.camera.elevation -= 0.3;
    viewer.camera.distance *= 0.6;
    viewer._render();
    return {
      azimuth: viewer.camera.azimuth,
      elevation: viewer.camera.elevation,
      distance: viewer.camera.distance,
      target: [...viewer.camera.target],
    };
  });

  // Driven the way a user drives it. The control is a listbox over a real
  // select — the platform draws a native popup in the platform's palette, which
  // is wrong over a dark viewport — so the click has to go through the trigger
  // and the option, and the select is checked afterwards for still holding the
  // value everything else reads.
  await page.locator('#viewer-variant-trigger').click();
  await expect(page.locator('#viewer-variant-menu')).toBeVisible();

  // The chevron is a mask whose mark is symmetric about the middle of its own
  // box, so it needs no nudge and gets none: its box sits on the field's centre
  // line in both states, and opening flips it about that line, which maps a
  // vertically centred shape onto itself. Drawn as two edges of a square it was
  // none of that — the mark sat off centre, each state needed a different
  // correction back, and the corrections were figures read off one browser's
  // rasterizer.
  const chevron = () => page.evaluate(() => {
    const trigger = document.getElementById('viewer-variant-trigger')!;
    const box = trigger.getBoundingClientRect();
    const mark = trigger.querySelector('.menu-picker-chevron')!.getBoundingClientRect();
    return +((mark.top + mark.height / 2) - (box.top + box.height / 2)).toFixed(2);
  });
  expect(await chevron()).toBe(0);

  await page.locator('#viewer-variant-menu .menu-picker-option[data-value="1"]').click();
  await expect(page.locator('#viewer-variant')).toHaveValue('1');
  await expect(page.locator('#viewer-variant-menu')).toBeHidden();
  expect(await chevron()).toBe(0);
  // Waiting on the console would be satisfied by the "Preview ready" the first
  // load already printed, so wait for the scene the picker rebuilds. It has to
  // be expect.poll rather than waitForFunction: the latter takes the promise an
  // async callback returns as its truthy result and stops waiting at once.
  await expect.poll(async () => (await emissiveOf()).index, { timeout: 10000 }).toBe(2);
  const emerald = await emissiveOf();

  // The primitive took a different material, and the one the variant names.
  // Neither is material 0: that is the fixture's fallback, which a reader that
  // understands the extension never shows.
  expect(ruby.index).toBe(1);
  expect(ruby.emissive[0]).toBeGreaterThan(0.5);
  expect(emerald.index).toBe(2);
  expect(emerald.emissive[1]).toBeGreaterThan(0.5);

  // The field keeps looking like the focused one afterwards. Styling only
  // focus-visible meant a field chosen with the mouse went back to looking
  // untouched the moment its list closed, while still being what the keyboard
  // would act on -- focus that is real but invisible.
  // Only what is on screen. Whether the field holds focus is asserted on its
  // own; folding it into this string would make the comparison differ for a
  // reason that has nothing to do with what the user can see.
  const paint = () => page.evaluate(() => {
    const style = getComputedStyle(document.querySelector('#viewer-variant-trigger')!);
    return `${style.borderColor}|${style.backgroundColor}`;
  });
  // Pointer away and focus dropped, then left to settle: these colours are
  // transitioned, so reading either end of the comparison too early samples a
  // value part way between and the comparison stops meaning anything.
  await page.mouse.move(0, 0);
  await page.evaluate(() => (document.querySelector('#viewer-variant-trigger') as HTMLElement).blur());
  await page.waitForTimeout(300);
  const resting = await paint();
  await page.locator('#viewer-variant-trigger').click();
  // The variant already in force, so what is under test is the click itself.
  await page.locator('#viewer-variant-menu .menu-picker-option[data-value="1"]').click();
  // Pointer away, or this measures :hover -- the cursor stays over the field a
  // click landed on, and hover paints it the same way focus does.
  await page.mouse.move(0, 0);
  // Compared once it has settled, not polled: `not.toBe` is satisfied by the
  // first sample that differs, and every sample during the fade back toward
  // resting differs. The transition is 140ms.
  await page.waitForTimeout(300);
  expect(await paint()).not.toBe(resting);
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('viewer-variant-trigger');

  // Keyboard use must survive the reload the choice kicks off. Arrowing in the
  // open list commits on every step, the commit rebuilds the preview, the
  // preview re-renders the panel and the panel syncs the picker -- which used
  // to replace the option buttons unconditionally, destroying the one holding
  // focus. A user pressing Down once landed on the body with a dead control.
  // Opened from the keyboard, which is the path that puts focus into the list;
  // a mouse-opened list leaves focus on the field, so arrows are the field's to
  // handle and there is no ring to jump around under the pointer.
  await page.locator('#viewer-variant-trigger').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#viewer-variant-menu')).toBeVisible();
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('viewer-variant-option-1');
  await page.keyboard.press('ArrowUp');
  await expect.poll(async () => (await emissiveOf()).index, { timeout: 10000 }).toBe(1);
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('viewer-variant-option-0');
  await page.keyboard.press('Escape');

  // And the view did not move. A variant swaps materials and nothing else, so
  // re-framing shows the user the same model from somewhere other than where
  // they had put it — which is what loading a scene normally does, and what
  // this path has to opt out of.
  const viewAfter = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const viewer = state.viewer;
    return {
      azimuth: viewer.camera.azimuth,
      elevation: viewer.camera.elevation,
      distance: viewer.camera.distance,
      target: [...viewer.camera.target],
    };
  });
  expect(viewAfter).toEqual(viewBefore);
});

/**
 * The list stays inside the control it belongs to, and inside the panel.
 *
 * Sized to its longest entry it grew wider than its trigger and out over the
 * panel edge; with enough entries it ran past the bottom of the sidebar, which
 * scrolls and therefore clips it. Both read as the list sliding away from the
 * control that opened it, and neither is visible with the two short variants
 * the other test uses -- so this one declares nine, one of them long.
 */
test('the variant list stays within its control and its panel', async ({ page }) => {
  await page.setViewportSize({ width: 1500, height: 700 });
  await page.goto('/index.html');
  await waitForConverterReady(page);
  const variants = [
    'Midnight Peacock Velvet with Contrast Stitching',
    'Beach', 'Street', 'Forest', 'Desert', 'Arctic', 'Volcano', 'Meadow', 'Harbour',
  ];
  await page.locator('#file-input').setInputFiles({
    name: 'many-variants.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(JSON.stringify({
      asset: { version: '2.0' },
      extensionsUsed: ['KHR_materials_variants'],
      extensions: { KHR_materials_variants: { variants: variants.map((name) => ({ name })) } },
      buffers: [{
        byteLength: 36,
        uri: 'data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA',
      }],
      bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 36 }],
      accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] }],
      materials: [{ name: 'Base' }, { name: 'Alt' }],
      meshes: [{
        primitives: [{
          attributes: { POSITION: 0 },
          material: 0,
          extensions: { KHR_materials_variants: { mappings: [{ material: 1, variants: [0] }] } },
        }],
      }],
      nodes: [{ mesh: 0 }],
      scenes: [{ nodes: [0] }],
      scene: 0,
    })),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  await page.locator('#viewer-variant-trigger').click();
  await expect(page.locator('#viewer-variant-menu')).toBeVisible();
  const geometry = await page.evaluate(() => {
    const box = (selector: string) => {
      const rect = document.querySelector(selector)!.getBoundingClientRect();
      return { left: Math.round(rect.left), right: Math.round(rect.right), bottom: Math.round(rect.bottom) };
    };
    const menu = document.querySelector('#viewer-variant-menu')!;
    return {
      trigger: box('#viewer-variant-trigger'),
      menu: box('#viewer-variant-menu'),
      sidebar: box('.sidebar'),
      scrolls: menu.scrollHeight > menu.clientHeight,
    };
  });

  // The row holding the current value is the field seen twice, so with the list
  // open the two are painted the same and stand the same height. They drifted
  // apart in three ways at once: the rows were taller, their text sat further
  // in, and the chosen one wore an accent bar the field had no counterpart for.
  // Hover has to stay distinct from both -- it answers where the pointer is,
  // not what is chosen, and both are on screen together.
  await page.mouse.move(0, 0);
  await page.waitForTimeout(300);
  // Composited, not declared. Comparing the two declarations passed while the
  // field and its chosen row rendered a shade apart, because the same
  // translucent fill sat on different backdrops -- the field on the panel, the
  // row on a menu tinted to look like the field. Only the colour that reaches
  // the screen settles it.
  const paints = await page.evaluate(() => {
    const rendered = (element: Element | null) => {
      const layers: number[][] = [];
      for (let node: Element | null = element; node; node = node.parentElement) {
        const match = getComputedStyle(node).backgroundColor.match(/rgba?\(([^)]+)\)/);
        if (!match) continue;
        const [red, green, blue, alpha = 1] = match[1].split(',').map(Number.parseFloat);
        if (alpha === 0) continue;
        layers.push([red, green, blue, alpha]);
        if (alpha === 1) break;
      }
      let [red, green, blue] = layers.pop() ?? [0, 0, 0];
      while (layers.length > 0) {
        const [r, g, b, a] = layers.pop()!;
        red = r * a + red * (1 - a);
        green = g * a + green * (1 - a);
        blue = b * a + blue * (1 - a);
      }
      return [red, green, blue].map(Math.round).join(',');
    };
    const of = (element: Element | null) => ({
      paint: `${rendered(element)}|${getComputedStyle(element!).color}`,
      height: Math.round(element!.getBoundingClientRect().height),
    });
    return {
      field: of(document.querySelector('#viewer-variant-trigger')),
      selected: of(document.querySelector('.menu-picker-option.selected')),
    };
  });
  expect(paints.selected.paint).toBe(paints.field.paint);
  expect(paints.selected.height).toBe(paints.field.height);

  await page.locator('#viewer-variant-option-1').hover();
  await page.waitForTimeout(300);
  const hovered = await page.evaluate(() => {
    const style = getComputedStyle(document.querySelector('#viewer-variant-option-1')!);
    return `${style.backgroundColor}|${style.color}`;
  });
  // Compared against the chosen row's own declaration, since both sit on the
  // same backdrop; what matters here is only that they are not the same fill.
  const selectedDeclared = await page.evaluate(() => {
    const style = getComputedStyle(document.querySelector('.menu-picker-option.selected')!);
    return `${style.backgroundColor}|${style.color}`;
  });
  expect(hovered).not.toBe(selectedDeclared);
  // Not lifted off the surface either: a shadow is what makes a list read as a
  // popup that arrived over the page rather than as part of what opened it.
  expect(await page.evaluate(() => getComputedStyle(document.querySelector('#viewer-variant-menu')!).boxShadow)).toBe('none');
  await page.mouse.move(0, 0);

  expect(geometry.menu.left).toBe(geometry.trigger.left);
  expect(geometry.menu.right).toBe(geometry.trigger.right);
  expect(geometry.menu.bottom).toBeLessThanOrEqual(geometry.sidebar.bottom);
  // Capped rather than truncated: every entry is still reachable.
  expect(geometry.scrolls).toBe(true);
  expect(await page.locator('#viewer-variant-menu .menu-picker-option').count()).toBe(9);
});

/**
 * Two pickers, one control.
 *
 * They sit on different surfaces, so each names its own colours and its own
 * border -- but everything that makes them the same control has to come out
 * the same, and it kept not doing. Each surface had been sizing its own field:
 * 28px tall with 14px of padding over the viewport, 27px with 9px in the
 * sidebar, at two different font sizes. The list takes its metrics from the
 * field it opens under, so the two lists came out different too, which is
 * exactly how it looked.
 *
 * One fixture carrying both a variant list and a clip list, because a gate that
 * measures one picker in one test and the other in another cannot see them
 * drift apart.
 */
test('the two pickers are the same control', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles({
    name: 'both.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(JSON.stringify({
      asset: { version: '2.0' },
      extensionsUsed: ['KHR_materials_variants'],
      extensions: { KHR_materials_variants: { variants: [{ name: 'Ruby' }, { name: 'Emerald' }] } },
      buffers: [{
        byteLength: 76,
        uri: 'data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAAAAAAAAgD8AAAAAAAAAAAAAAAAAAIA/AAAAAAAAAAAAAAAAAACAPw==',
      }],
      bufferViews: [
        { buffer: 0, byteOffset: 0, byteLength: 36 },
        { buffer: 0, byteOffset: 36, byteLength: 8 },
        { buffer: 0, byteOffset: 44, byteLength: 32 },
      ],
      accessors: [
        { bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] },
        { bufferView: 1, componentType: 5126, count: 2, type: 'SCALAR', min: [0], max: [1] },
        { bufferView: 2, componentType: 5126, count: 2, type: 'VEC4' },
      ],
      materials: [{ name: 'Base' }, { name: 'Alt' }],
      meshes: [{
        primitives: [{
          attributes: { POSITION: 0 },
          material: 0,
          extensions: { KHR_materials_variants: { mappings: [{ material: 1, variants: [0] }] } },
        }],
      }],
      nodes: [{ mesh: 0 }],
      // Two clips, so the clip list has an unchosen row to compare as well.
      animations: [{
        name: 'Spin',
        samplers: [{ input: 1, output: 2, interpolation: 'LINEAR' }],
        channels: [{ sampler: 0, target: { node: 0, path: 'rotation' } }],
      }, {
        name: 'Rest',
        samplers: [{ input: 1, output: 2, interpolation: 'LINEAR' }],
        channels: [{ sampler: 0, target: { node: 0, path: 'rotation' } }],
      }],
      scenes: [{ nodes: [0] }],
      scene: 0,
    })),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  const shapeOf = (field: string, menu: string) => page.evaluate(([fieldId, menuId]) => {
    // Everything that makes it look like itself, not only its size: the two
    // used to agree on metrics and still differ by a border, a corner radius
    // and a fill, because each surface dressed its own.
    const measure = (element: Element | null) => {
      const style = getComputedStyle(element!);
      return {
        // What a row and the field it stands for must share.
        text: [
          Math.round(element!.getBoundingClientRect().height),
          style.padding,
          style.fontSize,
          style.fontWeight,
          style.color,
          style.backgroundColor,
        ].join('|'),
        // What only the two pickers must share: a row has no border of its own
        // and no corners, because the list is what carries those.
        frame: [style.border, style.borderRadius, style.boxShadow].join('|'),
      };
    };
    return {
      field: measure(document.querySelector(fieldId)),
      row: measure(document.querySelector(`${menuId} .menu-picker-option:not(.selected)`)),
      chosen: measure(document.querySelector(`${menuId} .menu-picker-option.selected`)),
    };
  }, [field, menu]);

  // Settled before each reading: the field's colours are transitioned, so a
  // measurement taken as the list opens catches it part way there.
  await page.locator('#viewer-variant-trigger').click();
  await page.waitForTimeout(300);
  const variant = await shapeOf('#viewer-variant-trigger', '#viewer-variant-menu');
  await page.keyboard.press('Escape');
  await page.locator('#anim-clip-trigger').click();
  await page.waitForTimeout(300);
  const clip = await shapeOf('#anim-clip-trigger', '#anim-clip-menu');
  await page.keyboard.press('Escape');

  expect(clip).toEqual(variant);
  // Including the list itself, which is where the difference showed.
  const menus = await page.evaluate(() => {
    const paint = (selector: string) => {
      const style = getComputedStyle(document.querySelector(selector)!);
      return [style.backgroundColor, style.border, style.borderRadius, style.boxShadow].join('|');
    };
    return { variant: paint('#viewer-variant-menu'), clip: paint('#anim-clip-menu') };
  });
  expect(menus.clip).toBe(menus.variant);
  // And within each, the chosen row is shaped like the field it stands for
  // while an unchosen one only differs in weight.
  expect(variant.chosen.text).toBe(variant.field.text);
  expect(variant.row.text).not.toBe(variant.chosen.text);
});

test('EXT_mesh_gpu_instancing draws the mesh once per instance transform', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  // The fixture is authored rather than borrowed - no asset in the corpus uses
  // this extension - and it places four copies of one quad in a row. What the
  // gate asks is whether the copies are where their transforms put them: a
  // renderer that ignored the instancing would draw one quad at the centre and
  // leave the outer positions empty.
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'InstancedQuads.gltf'),
  );
  await expect(page.locator('#console')).toContainText('Preview ready');

  const samples = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const viewer = state.viewer;
    viewer.showGrid = false;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 9;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;
    viewer._render();
    const width = viewer.gl.drawingBufferWidth;
    const height = viewer.gl.drawingBufferHeight;
    const row = new Uint8Array(width * 4);
    viewer.gl.readPixels(0, Math.floor(height / 2), width, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, row);
    // The quads emit green, so a covered column is one where green leads.
    const covered = [];
    let run = null;
    for (let x = 0; x < width; x += 1) {
      const green = row[x * 4 + 1] > row[x * 4] + 20;
      if (green && !run) run = { start: x };
      if (!green && run) {
        covered.push({ ...run, end: x });
        run = null;
      }
    }
    if (run) covered.push({ ...run, end: width });
    return {
      count: state.currentSceneDocument.nodes[0].instancing?.count,
      instancing: state.viewer.scene.nodes[0].instancing?.count,
      bands: covered.map((band) => band.end - band.start),
      centres: covered.map((band) => (band.start + band.end) / 2),
      width,
    };
  });

  expect(samples.count).toBe(4);
  expect(samples.instancing).toBe(4);
  // Four separated copies across the row, evenly spaced: the fixture puts them
  // 1.5 apart, so what the frame must show is four bands whose centres are as
  // far from each other as the transforms say. A renderer that ignored the
  // instancing would draw one band in the middle.
  expect(samples.bands).toHaveLength(4);
  const gaps = samples.centres.slice(1).map((centre, index) => centre - samples.centres[index]);
  for (const gap of gaps) expect(Math.abs(gap - gaps[0])).toBeLessThan(gaps[0] * 0.15);
  // And centred on the node, which is where the copies were placed around.
  expect(Math.abs((samples.centres[0] + samples.centres[3]) / 2 - samples.width / 2)).toBeLessThan(4);
});

test('a mirrored node keeps the face that points at the camera', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  // A negative determinant reverses the winding of everything under it, which
  // glTF states and a scene built by mirroring one half relies on: a
  // character's second eye, its other hand. The fixture is the smallest case —
  // one quad, one plain node, one mirrored — and single-sided, so a renderer
  // that keeps its front-face rule culls the mirrored copy outright instead of
  // merely lighting it from behind.
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'MirroredQuads.gltf'),
  );
  await expect(page.locator('#console')).toContainText('Preview ready');

  const samples = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const viewer = state.viewer;
    viewer.showGrid = false;
    // Glare spreads a bright wall onto whatever stands in front of it, which
    // is a property of the output pass and not of the lighting this test is
    // about: with it on, moving the backdrop moves the model too.
    viewer.bloomStrength = 0;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 6;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;
    viewer._render();
    const width = viewer.gl.drawingBufferWidth;
    const height = viewer.gl.drawingBufferHeight;
    const row = new Uint8Array(width * 4);
    viewer.gl.readPixels(0, Math.floor(height / 2), width, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, row);
    // The quads emit green, so a covered column is one where green leads.
    const covered: { start: number; end: number }[] = [];
    let run: { start: number } | null = null;
    for (let x = 0; x < width; x += 1) {
      const green = row[x * 4 + 1] > row[x * 4] + 20;
      if (green && !run) run = { start: x };
      if (!green && run) {
        covered.push({ ...run, end: x });
        run = null;
      }
    }
    if (run) covered.push({ ...run, end: width });
    return {
      bands: covered.map((band) => band.end - band.start),
      centres: covered.map((band) => (band.start + band.end) / 2),
      width,
    };
  });

  // Both copies drawn, the same size, and placed symmetrically about the
  // centre: the mirrored one is what goes missing when the winding is wrong.
  expect(samples.bands).toHaveLength(2);
  expect(Math.abs(samples.bands[0] - samples.bands[1])).toBeLessThan(samples.bands[0] * 0.15);
  expect(Math.abs((samples.centres[0] + samples.centres[1]) / 2 - samples.width / 2)).toBeLessThan(4);
});

test('KHR_lights_punctual lights the scene from the node that places it', async ({ page }) => {
  await page.goto('/index.html');
  // A light is the first thing the portable document carries that is neither
  // geometry nor material, and the node it hangs on is what gives it a place.
  // So the fixture moves the node rather than the light: if the renderer baked
  // the position once, the second frame would look like the first.
  const observed = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });
    // A white rough quad facing the camera, lit by nothing but the light.
    const document_ = (lights: any, lightNode: any) => createSceneDocument({
      ...(lights ? { lights } : {}),
      materials: [{ baseColorFactor: [1, 1, 1, 1], metallicFactor: 0, roughnessFactor: 0.9 }],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1 }, indices: 2, material: 0 }] }],
      nodes: [
        { name: 'Quad', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 },
        ...(lightNode ? [lightNode] : []),
      ],
      rootNodes: lightNode ? [0, 1] : [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.showGrid = false;
    const sample = (lights: any, lightNode: any) => {
      viewer.setScene(buildViewerSceneFromDocument(document_(lights, lightNode)));
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 3;
      viewer.camera.azimuth = 0;
      viewer.camera.elevation = 0;
      viewer._render();
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(
        Math.floor(viewer.gl.drawingBufferWidth / 2),
        Math.floor(viewer.gl.drawingBufferHeight / 2),
        1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba,
      );
      return Array.from(rgba);
    };

    const placed = (translation: number[]) => ({
      name: 'Lamp', translation, rotation: [0, 0, 0, 1], scale: [1, 1, 1], light: 0,
    });
    const unlit = sample(null, null);
    const near = sample([{ type: 'point', color: [1, 0.2, 0.2], intensity: 12 }], placed([0, 0, 1]));
    const far = sample([{ type: 'point', color: [1, 0.2, 0.2], intensity: 12 }], placed([0, 0, 6]));
    // A spot aimed away from the quad reaches none of it: -Z is a light's
    // forward, so a lamp at +Z pointing at +Z looks the other way.
    const aimedAway = sample(
      [{ type: 'spot', color: [1, 0.2, 0.2], intensity: 12, innerConeAngle: 0, outerConeAngle: 0.3 }],
      { name: 'Lamp', translation: [0, 0, 1], rotation: [0, 1, 0, 0], scale: [1, 1, 1], light: 0 },
    );
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { unlit, near, far, aimedAway, glError };
  });

  expect(observed.glError).toBe(0);
  // The light reaches the surface.
  expect(observed.near[0]).toBeGreaterThan(observed.unlit[0] + 30);
  // And falls off with the square of the distance, so the node's place matters.
  expect(observed.far[0]).toBeLessThan(observed.near[0] - 30);
  // A cone pointed away delivers nothing, which is the node's rotation being read.
  expect(observed.aimedAway[0]).toBeLessThan(observed.unlit[0] + 10);
});

test('KHR_materials_anisotropy stretches the specular lobe along its rotation', async ({ page }) => {
  await page.goto('/index.html');
  // No asset in the corpus carries this one, so the fixture is built here: a
  // smooth metal quad whose lobe is combed in two different directions. If
  // the rotation were ignored, the two would be the same frame.
  const observed = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });
    const document_ = (comb: any) => createSceneDocument({
      materials: [{ baseColorFactor: [1, 1, 1, 1], metallicFactor: 1, roughnessFactor: 0.15, ...comb }],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1 }, indices: 2, material: 0 }] }],
      nodes: [{ name: 'Quad', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 }],
      rootNodes: [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.showGrid = false;
    const sample = (comb: any) => {
      viewer.setScene(buildViewerSceneFromDocument(document_(comb)));
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 3;
      viewer.camera.azimuth = 0.5;
      viewer.camera.elevation = 0.35;
      viewer._render();
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(
        Math.floor(viewer.gl.drawingBufferWidth / 2),
        Math.floor(viewer.gl.drawingBufferHeight / 2),
        1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba,
      );
      return Array.from(rgba);
    };

    const isotropic = sample({});
    const combedAcross = sample({ anisotropyStrength: 0.9, anisotropyRotation: 0 });
    const combedAlong = sample({ anisotropyStrength: 0.9, anisotropyRotation: 1.5708 });
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { isotropic, combedAcross, combedAlong, glError };
  });

  const brightness = (pixel: number[]) => pixel[0] + pixel[1] + pixel[2];
  expect(observed.glError).toBe(0);
  // Combing the surface changes what the lobe gathers.
  expect(Math.abs(brightness(observed.combedAcross) - brightness(observed.isotropic))).toBeGreaterThan(6);
  // And which way it is combed matters, which is the rotation being read.
  expect(Math.abs(brightness(observed.combedAcross) - brightness(observed.combedAlong))).toBeGreaterThan(6);
});

test('KHR_materials_transmission shows what is behind the surface', async ({ page }) => {
  await page.goto('/index.html');
  // Transmission is the one extension that cannot be shaded from the material
  // alone: it reads the frame the opaque pass produced. So the fixture puts a
  // coloured opaque quad behind a transmissive one and asks whether its colour
  // arrives - which fails both if the surface does not refract and if it
  // refracts a frame that was captured at the wrong moment.
  const observed = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });
    const document_ = (front: any, emissiveStrength = 1) => createSceneDocument({
      materials: [
        // Behind: a green emitter, so what shows through is unmistakably it.
        {
          baseColorFactor: [0, 0, 0, 1],
          metallicFactor: 0,
          roughnessFactor: 1,
          emissiveFactor: [0, 1, 0],
          emissiveStrength,
        },
        // In front: white, because the spec's BTDF tints what passes through
        // by the base colour. Black glass transmits nothing, which would make
        // this fixture measure the tint rather than the transmission.
        { baseColorFactor: [1, 1, 1, 1], metallicFactor: 0, roughnessFactor: 0.05, ...front },
      ],
      accessors: [
        // Behind: a green stripe rather than a wall, so a ray that leaves the
        // glass at a different angle can land off it.
        accessor(new Float32Array([-0.45, -2, -1, 0.45, -2, -1, 0.45, 2, -1, -0.45, 2, -1]), 3),
        accessor(new Float32Array([-1, -1, 0.5, 1, -1, 0.5, 1, 1, 0.5, -1, 1, 0.5]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{
        primitives: [
          { attributes: { POSITION: 0, NORMAL: 2 }, indices: 3, material: 0 },
          { attributes: { POSITION: 1, NORMAL: 2 }, indices: 3, material: 1 },
        ],
      }],
      nodes: [{ name: 'Quads', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 }],
      rootNodes: [0],
    });

    // A viewer of its own per sample: a snapshot survives between frames, so a
    // reused one would let the previous frame stand in for this one's opaque
    // pass - and then drawing the transmissive quad too early would still look
    // right.
    let glError = 0;
    const sample = (front: any, emissiveStrength?: number) => {
      const canvas = document.createElement('canvas');
      canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
      document.body.appendChild(canvas);
      const viewer = new Viewer(canvas);
      viewer.showGrid = false;
    // These are sixty-four texels square, so the frame can be drawn at twice
    // that and averaged down for nothing. What is measured here is a material,
    // and the finest sampling available is what keeps the margins about the
    // material rather than about how coarsely it was sampled.
    viewer.supersample = true;
      // What is behind the glass here emits its own light, and what is in
      // front of it reflects the room. Turning the room down is what leaves
      // the measurement to the first of those: at full strength the white
      // pane's own reflection sits over the green it transmits, and how far a
      // dispersed channel moved stops being legible in the row.
      viewer.iblIntensity = 0.25;
      viewer.setScene(buildViewerSceneFromDocument(document_(front, emissiveStrength)));
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 4;
      viewer.camera.azimuth = 0.45;
      viewer.camera.elevation = 0;
      viewer._render();
      // A whole scanline rather than one pixel: dispersion moves a channel
      // sideways by a few texels, and which texel it lands on depends on the
      // drawing buffer's size. What the row says - this channel moved, that
      // one did not - does not.
      const width = viewer.gl.drawingBufferWidth;
      const row = new Uint8Array(width * 4);
      viewer.gl.readPixels(
        0, Math.floor(viewer.gl.drawingBufferHeight / 2),
        width, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, row,
      );
      glError = glError || viewer.gl.getError();
      viewer.dispose();
      canvas.remove();
      const centre = (width >> 1) * 4;
      return { centre: Array.from(row.subarray(centre, centre + 4)), row: Array.from(row) };
    };

    const opaque = sample({});
    const clear = sample({ transmissionFactor: 1 });
    // KHR_materials_dispersion: the same glass, same thickness, with the
    // channels pulled apart - so the three rays leave at three angles and land
    // in three places. The control has to carry the thickness too, or what it
    // measures is the refraction offset rather than the dispersion.
    const thick = sample({ transmissionFactor: 1, thicknessFactor: 2 });
    const dispersed = sample({ transmissionFactor: 1, thicknessFactor: 2, dispersion: 4 });
    // The same pair at the index of air, where the surface does not refract.
    const straight = sample({ transmissionFactor: 1, thicknessFactor: 2, ior: 1 });
    const straightDispersed = sample({
      transmissionFactor: 1, thicknessFactor: 2, ior: 1, dispersion: 4,
    });
    // Mirror-smooth glass against glass at the floor the specular lobes need.
    // The lobes see the same roughness either way; the only thing that can
    // tell these two apart is which mip of the frame behind the transmission
    // reads, which is the whole question.
    const smooth_ = sample({ transmissionFactor: 1, roughnessFactor: 0 });
    const atFloor = sample({ transmissionFactor: 1, roughnessFactor: 0.045 });
    // The same glass filled with a green-absorbing medium: what comes through
    // is what the volume left of it.
    const tinted = sample({
      transmissionFactor: 1,
      thicknessFactor: 1,
      attenuationDistance: 0.35,
      attenuationColor: [1, 0.1, 0.1],
    });
    return {
      opaque, clear, tinted, thick, dispersed, straight, straightDispersed,
      smooth: smooth_, atFloor, glError,
    };
  });

  expect(observed.glError).toBe(0);
  // What separates the two is not brightness but colour: the surface is lit by
  // a neutral environment either way, so green standing out from red is the
  // emitter behind arriving and nothing else. Comparing absolute levels would
  // measure how bright the environment is.
  expect(Math.abs(observed.opaque.centre[1] - observed.opaque.centre[0])).toBeLessThan(20);
  expect(observed.clear.centre[1] - observed.clear.centre[0]).toBeGreaterThan(40);
  // With a volume that absorbs green, less of it does.
  expect(observed.tinted.centre[1]).toBeLessThan(observed.clear.centre[1] - 20);

  // What dispersion does is separate the ends of the spectrum: the red end
  // bends least and the blue end most, so where the glass shows an edge the
  // two land in different places and the channels come apart. Measured as the
  // widest gap between them along the row, against the same glass at the same
  // thickness - which is the extension rather than a brighter or dimmer
  // refraction. Not "green stays put": every channel is now built from a dozen
  // wavelengths of its own, and only the whole spectrum has a fixed point.
  const largestShift = (channel: number, a: { row: number[] }, b: { row: number[] }) => a.row.reduce(
    (most: number, value: number, index: number) => (
      index % 4 === channel ? Math.max(most, Math.abs(value - b.row[index])) : most
    ), 0,
  );
  const widestSplit = (sample: { row: number[] }) => sample.row.reduce(
    (most: number, value: number, index: number) => (
      index % 4 === 0 ? Math.max(most, Math.abs(value - sample.row[index + 2])) : most
    ), 0,
  );
  expect(largestShift(0, observed.dispersed, observed.thick)).toBeGreaterThan(5);
  expect(widestSplit(observed.dispersed)).toBeGreaterThan(widestSplit(observed.thick) * 3);

  // And at the index of air there is no dispersion to have: light that is not
  // bent at all is not bent by wavelength either. This is what a spread stated
  // as a bare multiple of the factor gets wrong - it splits the channels of a
  // surface that does not refract.
  for (const channel of [0, 1, 2]) {
    expect(largestShift(channel, observed.straightDispersed, observed.straight)).toBeLessThan(3);
  }

  // Roughness reaches transmission unclamped. The floor the specular lobes
  // need is a lie about the surface, and spending it on the mip level makes a
  // pane the asset called mirror-smooth read the level below - which is what
  // a filament seen through glass shows as steps. Clamped, these two samples
  // are the same surface and the rows come out identical.
  expect(largestShift(1, observed.smooth, observed.atFloor)).toBeGreaterThan(4);
});

test('KHR_materials_iridescence tints the specular lobe by film thickness', async ({ page }) => {
  await page.goto('/index.html');
  // A thin film reinforces the wavelengths its thickness suits, so the same
  // material at two thicknesses must reflect two different colours. That is
  // what separates the extension from a plain tint: nothing about the material
  // changes except a distance in nanometres.
  const observed = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });
    // A smooth black dielectric: its specular reflectance is the 4% the core
    // model implies, which leaves the film room to change it. A white metal
    // reflects everything already, and interference has nothing to add.
    const document_ = (film: any) => createSceneDocument({
      materials: [{
        baseColorFactor: [0, 0, 0, 1],
        metallicFactor: 0,
        roughnessFactor: 0.05,
        ...film,
      }],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1 }, indices: 2, material: 0 }] }],
      nodes: [{ name: 'Quad', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 }],
      rootNodes: [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.showGrid = false;
    // These are sixty-four texels square, so the frame can be drawn at twice
    // that and averaged down for nothing. What is measured here is a material,
    // and the finest sampling available is what keeps the margins about the
    // material rather than about how coarsely it was sampled.
    viewer.supersample = true;
    const sample = (film: any) => {
      viewer.setScene(buildViewerSceneFromDocument(document_(film)));
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 3;
      viewer.camera.azimuth = 0.6;
      viewer.camera.elevation = 0.2;
      viewer._render();
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(
        Math.floor(viewer.gl.drawingBufferWidth / 2),
        Math.floor(viewer.gl.drawingBufferHeight / 2),
        1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba,
      );
      return Array.from(rgba);
    };

    const plain = sample({});
    const thin = sample({
      iridescenceFactor: 1, iridescenceIor: 1.8,
      iridescenceThicknessMinimum: 180, iridescenceThicknessMaximum: 180,
    });
    const thick = sample({
      iridescenceFactor: 1, iridescenceIor: 1.8,
      iridescenceThicknessMinimum: 520, iridescenceThicknessMaximum: 520,
    });
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { plain, thin, thick, glError };
  });

  const hue = (pixel: number[]) => [pixel[0] - pixel[1], pixel[1] - pixel[2]];
  expect(observed.glError).toBe(0);
  // The film colours a surface that was neutral without it.
  expect(Math.abs(hue(observed.thin)[0] - hue(observed.plain)[0])
    + Math.abs(hue(observed.thin)[1] - hue(observed.plain)[1])).toBeGreaterThan(6);
  // And the colour is the thickness talking, not a constant tint.
  expect(Math.abs(hue(observed.thin)[0] - hue(observed.thick)[0])
    + Math.abs(hue(observed.thin)[1] - hue(observed.thick)[1])).toBeGreaterThan(6);
});

test('KHR_materials_sheen shows on the surface it is set on', async ({ page }) => {
  await page.goto('/index.html');
  // Reading an extension and shading it are separate claims, and the gates so
  // far only made the first. This one renders the same quad twice, alike but
  // for the sheen colour, and requires the frame to differ: a table entry with
  // no GLSL behind it passes every other check in the suite.
  const observed = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
    ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });
    // Rough and black: everything the frame shows comes from the sheen lobe,
    // and a lit dielectric would drown it.
    const document_ = (sheen: any) => createSceneDocument({
      materials: [{
        baseColorFactor: [0, 0, 0, 1],
        metallicFactor: 0,
        roughnessFactor: 1,
        ...sheen,
      }],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1 }, indices: 2, material: 0 }] }],
      nodes: [{ name: 'Quad', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 }],
      rootNodes: [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.showGrid = false;
    // Off-axis, because a sheen lobe is retroreflective: head-on it returns
    // the least it ever will.
    const sample = (sheen: any) => {
      viewer.setScene(buildViewerSceneFromDocument(document_(sheen)));
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 3;
      viewer.camera.azimuth = 1.35;
      viewer.camera.elevation = 0.15;
      viewer._render();
      // Read the frame, not the canvas: what the material did is a quantity of
      // light, and the tone curve compresses differences near the top of its
      // range to almost nothing. A threshold on the picture would be a
      // threshold on the display transform.
      const gl = viewer.gl;
      const scene = viewer._sceneTarget;
      const radiance = new Float32Array(4);
      gl.bindFramebuffer(gl.FRAMEBUFFER, scene.resolveFramebuffer);
      gl.readPixels(
        scene.renderWidth >> 1, scene.renderHeight >> 1,
        1, 1, gl.RGBA, gl.FLOAT, radiance,
      );
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return Array.from(radiance);
    };

    const plain = sample({});
    const sheened = sample({ sheenColorFactor: [1, 0.2, 0.2], sheenRoughnessFactor: 0.4 });
    const rougher = sample({ sheenColorFactor: [1, 0.2, 0.2], sheenRoughnessFactor: 1 });
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { plain, sheened, rougher, glError };
  });

  expect(observed.glError).toBe(0);
  // The sheen is red, and it is the only thing on a black rough surface that
  // could be. Measured as light, so the margins are fractions of the surface
  // rather than of whatever the output pass does with it.
  expect(observed.sheened[0]).toBeGreaterThan(observed.plain[0] * 1.3);
  expect(observed.sheened[0]).toBeGreaterThan(observed.sheened[1] * 1.3);
  // Roughness drives the lobe, so it is read rather than defaulted.
  expect(Math.abs(observed.sheened[0] - observed.rougher[0]))
    .toBeGreaterThan(observed.sheened[0] * 0.05);
});

test('the display panel changes the viewing conditions and nothing else', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);
  // The three settings the reference viewer's Display panel opens with, and the
  // three this one carries: which curve maps light, how much of it is let in,
  // and how strongly the environment shines. None of them touches the file, so
  // the summary must read the same before and after.
  await page.locator('#file-input').setInputFiles(
    path.join(repoRoot, 'testdata', 'MirroredQuads.gltf'),
  );
  await expect(page.locator('#console')).toContainText('Preview ready');

  const panel = page.locator('#viewer-display-panel');
  await expect(panel).toBeHidden();
  await page.locator('#viewer-display').click();
  await expect(panel).toBeVisible();

  const sample = () => page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const viewer = state.viewer;
    viewer.showGrid = false;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 6;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;
    viewer._render();
    const gl = viewer.gl;
    // The quad is found rather than guessed at: where it lands across the
    // frame depends on the canvas's aspect, and a fixed fraction that misses
    // it would sample the wall and call it the model.
    const width = gl.drawingBufferWidth;
    const row = new Uint8Array(width * 4);
    gl.readPixels(0, gl.drawingBufferHeight >> 1, width, 1, gl.RGBA, gl.UNSIGNED_BYTE, row);
    const covered = [];
    for (let x = 0; x < width; x += 1) if (row[x * 4 + 1] > row[x * 4] + 20) covered.push(x);
    // The middle half of the run, averaged: which pixels count as covered
    // shifts by one as the wall behind them changes, and a single pixel taken
    // from the end of that list can land on an antialiased edge.
    const inner = covered.slice(covered.length >> 2, covered.length - (covered.length >> 2));
    const pixel = [0, 1, 2].map((channel) => Math.round(
      inner.reduce((sum, x) => sum + row[x * 4 + channel], 0) / Math.max(inner.length, 1)));
    // A corner, where the fixture puts no geometry: that is the room itself.
    const backdrop = new Uint8Array(4);
    gl.readPixels(2, gl.drawingBufferHeight - 3, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, backdrop);
    return {
      covered: covered.length,
      pixel,
      backdrop: [...backdrop].slice(0, 3),
      toneMap: viewer.toneMap,
      exposure: viewer.exposure,
      iblIntensity: viewer.iblIntensity,
      backdropLevel: viewer.backdropLevel,
    };
  });

  const neutral = await sample();
  expect(neutral.covered).toBeGreaterThan(0);
  expect(neutral.exposure).toBe(1);
  expect(neutral.iblIntensity).toBe(1);

  // The environment's own strength: twice the light on a surface that is lit
  // by nothing else.
  await page.locator('#display-ibl').fill('0.3');
  await page.locator('#display-ibl').dispatchEvent('input');
  const lit = await sample();
  expect(lit.iblIntensity).toBeCloseTo(2, 1);
  expect(lit.pixel[0]).toBeGreaterThan(neutral.pixel[0] + 4);
  await page.locator('#display-ibl').fill('0');
  await page.locator('#display-ibl').dispatchEvent('input');

  // A stop of exposure is a factor of two in the light, which cannot leave the
  // frame where it was. Measured on the red channel: green is the emitter's
  // own and sits near white already, where another stop has nowhere to go.
  await page.locator('#display-exposure').fill('1');
  await page.locator('#display-exposure').dispatchEvent('input');
  const brighter = await sample();
  expect(brighter.exposure).toBeCloseTo(2, 5);
  await expect(page.locator('#display-exposure-value')).toContainText('2.00');
  expect(brighter.pixel[0]).toBeGreaterThan(neutral.pixel[0] + 4);

  // The curve is a choice, and choosing another one shows another picture.
  await page.locator('#display-tone-map-trigger').click();
  await page.locator('#display-tone-map-menu .menu-picker-option[data-value="1"]').click();
  const filmic = await sample();
  expect(filmic.toneMap).toBe(1);
  await expect(page.locator('#display-tone-map-label')).toContainText('ACES');
  expect(filmic.pixel).not.toEqual(lit.pixel);

  // The backdrop is the room a fraction down, and moving it leaves what the
  // room lights alone: the quad keeps the colour it had, the wall does not.
  await page.locator('#display-backdrop').fill('1');
  await page.locator('#display-backdrop').dispatchEvent('input');
  const wall = await sample();
  expect(wall.backdropLevel).toBeCloseTo(1, 5);
  await expect(page.locator('#display-backdrop-value')).toContainText('100%');
  expect(wall.backdrop[1]).toBeGreaterThan(filmic.backdrop[1] + 8);
  // The model does not follow the wall: what is left is a level or two, which
  // is where the multisampled edge of the quad falls inside the averaged span.
  for (let channel = 0; channel < 3; channel += 1) {
    expect(Math.abs(wall.pixel[channel] - filmic.pixel[channel])).toBeLessThanOrEqual(4);
  }

  // And Reset puts all four back where they started, frame included.
  await page.locator('#display-reset').click();
  const reset = await sample();
  expect(reset.toneMap).toBe(neutral.toneMap);
  expect(reset.exposure).toBe(neutral.exposure);
  expect(reset.iblIntensity).toBe(neutral.iblIntensity);
  expect(reset.backdropLevel).toBe(neutral.backdropLevel);
  for (let channel = 0; channel < 3; channel += 1) {
    expect(Math.abs(reset.pixel[channel] - neutral.pixel[channel])).toBeLessThanOrEqual(4);
  }
});

test('the frame stays light until the output pass, which spreads glare and maps tones', async ({ page }) => {
  await page.goto('/index.html');
  // Everything is drawn into one linear frame and turned into a picture once,
  // at the end. That is what makes every average in between mean something:
  // the multisample resolve, the mip chain a rough refraction reads, the glare
  // pyramid. A surface that tone mapped its own output would poison all three,
  // and a transmissive one reading such a frame would refract it twice over.
  const observed = await page.evaluate(async () => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }, { TONE_MAP_ACES }] = await Promise.all([
      import('/viewer.js' as string),
      import('/scene-document.js' as string),
      import('/scene-document-viewer.js' as string),
      import('/viewer/shaders.js' as string),
    ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });
    // A blended quad in front of an opaque one, in the wrong order in the
    // scene: the opaque quad is second. Drawing them as they come would put
    // the blend underneath. The transmissive quad is what makes the copy
    // happen at all; it sits behind the opaque one, so it is depth-rejected
    // and contributes no pixel of its own.
    const materials = [
      { baseColorFactor: [0, 0, 1, 0.5], alphaMode: 'BLEND', emissiveFactor: [0, 0, 1] },
      // Far brighter than white, like a filament: the case the linear frame
      // and the glare pass both exist for.
      { baseColorFactor: [1, 0, 0, 1], emissiveFactor: [1, 0, 0], emissiveStrength: 25 },
      { baseColorFactor: [1, 1, 1, 1], metallicFactor: 0, roughnessFactor: 0, transmissionFactor: 1 },
    ];
    const sceneOf = (count: number) => createSceneDocument({
      materials: materials.slice(0, count),
      accessors: [
        accessor(new Float32Array([-1, -1, 1, 1, -1, 1, 1, 1, 1, -1, 1, 1]), 3),
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
        accessor(new Float32Array([-1, -1, -1, 1, -1, -1, 1, 1, -1, -1, 1, -1]), 3),
      ],
      meshes: [{
        primitives: [
          { attributes: { POSITION: 0, NORMAL: 2 }, indices: 3, material: 0 },
          { attributes: { POSITION: 1, NORMAL: 2 }, indices: 3, material: 1 },
          { attributes: { POSITION: 4, NORMAL: 2 }, indices: 3, material: 2 },
        ].slice(0, count),
      }],
      // Turned about the view axis, so the edges cross texels at an angle
      // instead of landing on their boundaries. An axis-aligned edge says
      // nothing about whether the frame is antialiased.
      nodes: [{
        name: 'Quads',
        translation: [0, 0, 0],
        rotation: [0, 0, Math.sin(0.175), Math.cos(0.175)],
        scale: [1, 1, 1],
        mesh: 0,
      }],
      rootNodes: [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.showGrid = false;
    // These are sixty-four texels square, so the frame can be drawn at twice
    // that and averaged down for nothing. What is measured here is a material,
    // and the finest sampling available is what keeps the margins about the
    // material rather than about how coarsely it was sampled.
    viewer.supersample = true;
    // The curve modelled at the bottom of this test is the filmic one, so that
    // is the one the frame is drawn through. Which curve is shown is a viewing
    // choice; what is asserted here is that no curve acts before the output
    // pass, and that one is what it does.
    viewer.toneMap = TONE_MAP_ACES;
    // Glare is measured on its own below; everything in between is compared
    // against the tone curve, which has to be the only thing acting.
    viewer.bloomStrength = 0;
    const frame = (count: number) => {
      viewer.setScene(buildViewerSceneFromDocument(sceneOf(count)));
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 5;
      viewer.camera.azimuth = 0;
      viewer.camera.elevation = 0;
      viewer._render();
    };

    const gl = viewer.gl;
    const readFloat = (framebuffer: any, x: number, y: number) => {
      const pixel = new Float32Array(4);
      gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
      gl.readPixels(x, y, 1, 1, gl.RGBA, gl.FLOAT, pixel);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return [...pixel];
    };
    const readCanvas = (x: number, y: number) => {
      const pixel = new Uint8Array(4);
      gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
      return [...pixel];
    };

    // Nothing transmits, so the copy is never taken and stays as cleared.
    frame(2);
    const scene = viewer._sceneTarget;
    const centre = [scene.renderWidth >> 1, scene.renderHeight >> 1];
    const withoutTransmission = readFloat(scene.captureFramebuffer, centre[0], centre[1]);

    frame(3);
    const capturePixel = readFloat(scene.captureFramebuffer, centre[0], centre[1]);
    // Where the canvas's corner texel sits in a frame drawn wider than it.
    const inFrame = (x: number, size: number, renderSize: number) => Math.round(
      renderSize * (0.5 + ((x + 0.5) / size * 2 - 1) * 0.5 / scene.guard));
    const cornerAt = [
      inFrame(1, gl.drawingBufferWidth, scene.renderWidth),
      inFrame(1, gl.drawingBufferHeight, scene.renderHeight),
    ];
    const captureCorner = readFloat(scene.captureFramebuffer, cornerAt[0], cornerAt[1]);
    const canvasCorner = readCanvas(1, 1);
    const canvasPixel = readCanvas(gl.drawingBufferWidth >> 1, gl.drawingBufferHeight >> 1);
    // A quarter down the canvas, mapped into the wider frame: a row measured a
    // quarter down the *frame* would sit in the guard, where the fixture put
    // no geometry.
    const rowY = inFrame(gl.drawingBufferHeight >> 2, gl.drawingBufferHeight, scene.renderHeight);
    const captureRow = [];
    for (let x = 0; x < scene.renderWidth; x += 1) {
      captureRow.push(readFloat(scene.captureFramebuffer, x, rowY)[0]);
    }
    const readError = gl.getError();

    // Glare, measured where the geometry put none: background beside the
    // emitter, with the pass off and then on.
    const probe = [Math.max(1, (gl.drawingBufferWidth >> 1) - 24), gl.drawingBufferHeight >> 1];
    const withoutGlare = readCanvas(probe[0], probe[1]);
    viewer.bloomStrength = 0.5;
    viewer._render();
    const withGlare = readCanvas(probe[0], probe[1]);
    viewer.bloomStrength = 0;

    // A resize has to reallocate: the attachments are allocated at a fixed
    // size, and a stale one would hold the frame at the wrong scale.
    const before = viewer._sceneTarget;
    canvas.width = gl.drawingBufferWidth + 32;
    canvas.height = gl.drawingBufferHeight + 32;
    viewer._render();
    const reallocated = viewer._sceneTarget !== before
      && viewer._sceneTarget.width === gl.drawingBufferWidth;

    const glError = gl.getError();
    viewer.dispose();
    canvas.remove();
    return {
      withoutTransmission, capturePixel, captureCorner, captureRow, canvasCorner, canvasPixel,
      withoutGlare, withGlare, reallocated, glError, readError,
      hdr: scene.hdr, samples: scene.samples, scale: scene.scale, guard: scene.guard,
      size: [scene.width, scene.height],
      renderSize: [scene.renderWidth, scene.renderHeight],
    };
  });

  expect(observed.glError).toBe(0);
  expect(observed.readError).toBe(0);
  expect(observed.reallocated).toBe(true);
  expect(observed.hdr).toBe(true);
  // Wider than it is shown, by the guard the refracted rays are drawn for.
  expect(observed.guard).toBeGreaterThanOrEqual(1);
  expect(observed.renderSize).toEqual(
    observed.size.map((side) => Math.round(side * observed.scale * observed.guard)));

  // A scene with nothing to refract never takes the copy.
  expect(observed.withoutTransmission.slice(0, 3)).toEqual([0, 0, 0]);

  // The copy holds the opaque quad and nothing else - red, no blue - at its
  // own brightness. Twenty-five times white has to survive as twenty-five.
  expect(observed.capturePixel[0]).toBeGreaterThan(10);
  expect(observed.capturePixel[2]).toBeLessThan(observed.capturePixel[0] / 2);
  // The canvas holds the blend over it, so blue has arrived by then.
  expect(observed.canvasPixel[2]).toBeGreaterThan(100);

  // Coverage is sampled by the samples and the scale together: either alone
  // leaves a staircase on anything thin and much brighter than white.
  expect(observed.samples * observed.scale * observed.scale).toBeGreaterThanOrEqual(8);
  const full = observed.capturePixel[0];
  const partlyCovered = observed.captureRow.filter((red) => red > 0.05 * full && red < 0.8 * full);
  expect(partlyCovered.length).toBeGreaterThan(0);

  // The frame is light, and the output pass is what makes it a picture: tone
  // mapped and encoded, the corner of the frame is the corner of the canvas.
  // Equal without the curve would mean something had mapped tones too early.
  const toneCurve = (x: number) => {
    const value = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    return Math.min(Math.max(value, 0), 1);
  };
  const toneMap = (rgb: number[]) => {
    const level = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    if (level <= 0) return [0, 0, 0];
    const mapped = toneCurve(level);
    const scaled = rgb.map((channel) => channel * (mapped / level));
    const overflow = Math.min(Math.max(Math.max.apply(null, scaled) - 1, 0), 1);
    return scaled.map((channel) => Math.min(Math.max(
      channel * (1 - overflow) + mapped * overflow, 0), 1));
  };
  const asPicture = toneMap(observed.captureCorner.slice(0, 3))
    .map((channel) => Math.round(255 * channel ** (1 / 2.2)));
  for (let channel = 0; channel < 3; channel += 1) {
    expect(Math.abs(asPicture[channel] - observed.canvasCorner[channel])).toBeLessThanOrEqual(3);
    expect(Math.abs(observed.captureCorner[channel] * 255 - observed.canvasCorner[channel]))
      .toBeGreaterThan(2);
  }

  // And the glare pass spreads light where the geometry put none: background
  // beside an emitter twenty-five times brighter than white is measurably
  // lighter with the pyramid than without it.
  expect(observed.withGlare[0]).toBeGreaterThan(observed.withoutGlare[0] + 4);
});

test('every material extension factor the table declares reaches the shader', async ({ page }) => {
  await page.goto('/index.html');
  // The uniform name follows from the property name, so declaring a field in
  // the extension table is all it takes for the renderer to send it. The half
  // that cannot be derived is the GLSL that reads it, and a field with no
  // uniform behind it fails silently: setting a null location is a no-op, and
  // the shader goes on using whatever the core model implies.
  const observed = await page.evaluate(async () => {
    const [{ Viewer }, { MATERIAL_EXTENSION_UNIFORMS }] = await Promise.all([
      import('/viewer.js' as string),
      import('/material-extensions.js' as string),
    ]);
    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:8px;height:8px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    // The barest program there is: if a factor survives here, it survives in
    // every richer permutation too.
    const surface = viewer.surfacePrograms.get([]);
    const missing = MATERIAL_EXTENSION_UNIFORMS
      .filter(({ uniform }: any) => surface.uniforms[uniform] == null)
      .map(({ property, uniform }: any) => `${property} -> ${uniform}`);
    const declared = MATERIAL_EXTENSION_UNIFORMS.map(({ uniform }: any) => uniform);
    viewer.dispose();
    canvas.remove();
    return { missing, declared };
  });

  expect(observed.missing).toEqual([]);
  // The list is derived, so a table that lost its factors would pass the check
  // above by having nothing to check.
  expect(observed.declared).toEqual(expect.arrayContaining([
    'uIor', 'uSpecularFactor', 'uSpecularColorFactor', 'uClearcoatFactor', 'uClearcoatRoughnessFactor',
  ]));
});

test('a morphed mesh keeps its material textures', async ({ page }) => {
  await page.goto('/index.html');
  // The morph deltas are a sampler2DArray and the material maps are sampler2D,
  // and GL forbids one texture unit being addressed as both in a single draw.
  // Nothing in the code said which units were free, so the morph array and the
  // KHR_materials_specular slot both took unit 9 — legal to bind, invalid to
  // draw with. A mesh that morphs *and* carries a specular map is the only
  // arrangement where the two meet.
  const observed = await page.evaluate(async (pngBytes) => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }, { hydrateSceneTextures }] =
      await Promise.all([
        import('/viewer.js' as string),
        import('/scene-document.js' as string),
        import('/scene-document-viewer.js' as string),
        import('/scene-document-textures.js' as string),
      ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });

    const document_ = createSceneDocument({
      resources: [{ mimeType: 'image/png', bytes: new Uint8Array(pngBytes), name: 'specular.png' }],
      textures: [{ resource: 0, sampler: {} }],
      materials: [{
        baseColorFactor: [0, 0, 0, 1],
        metallicFactor: 0,
        roughnessFactor: 1,
        // Emissive reads back as an exact colour whatever the environment does,
        // so "the draw happened" and "the draw was skipped" are two numbers
        // rather than two shades.
        emissiveFactor: [1, 0, 0],
        specularFactor: 0.5,
        specularTexture: { texture: 0 },
      }],
      accessors: [
        // At rest the quad sits behind the camera target's left edge; the morph
        // target is what brings it over the centre, so a draw that never ran
        // leaves the background there.
        accessor(new Float32Array([-3, -1, 0, -1, -1, 0, -1, 1, 0, -3, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Float32Array([2, 0, 0, 2, 0, 0, 2, 0, 0, 2, 0, 0]), 3),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{
        weights: [1],
        primitives: [{
          attributes: { POSITION: 0, NORMAL: 1 },
          targets: [{ POSITION: 2 }],
          indices: 3,
          material: 0,
        }],
      }],
      nodes: [{ name: 'Quad', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0, weights: [1] }],
      rootNodes: [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);
    viewer.setScene(await hydrateSceneTextures(buildViewerSceneFromDocument(document_)));
    viewer.showGrid = false;
    viewer.camera.target.set([0, 0, 0]);
    viewer.camera.distance = 4;
    viewer.camera.azimuth = 0;
    viewer.camera.elevation = 0;
    viewer._render();
    const rgba = new Uint8Array(4);
    viewer.gl.readPixels(32, 32, 1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba);
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { pixel: Array.from(rgba), glError };
  }, Array.from(solidColorPng()));

  expect(observed.glError).toBe(0);
  // The morphed quad covers the centre and emits red. Red *dominant* rather
  // than green *absent*: a colour bright enough to leave the display gamut
  // walks toward white on the way out, so the other channels are not zero and
  // a threshold on them would be a threshold on the tone curve.
  expect(observed.pixel[0]).toBeGreaterThan(200);
  expect(observed.pixel[0] - observed.pixel[1]).toBeGreaterThan(60);
  expect(observed.pixel[1] - observed.pixel[2]).toBeLessThan(30);
});

test('a SceneDocument texture only reaches the GPU once it is hydrated', async ({ page }) => {
  await page.goto('/index.html');
  // The document carries texture bytes and no decoded image, because the
  // adapter that builds the scene from it is deliberately DOM-free. Rendered as
  // it arrives, every texture is the opaque white texel uploadImage starts with;
  // the emissive slot is used here because it is additive and independent of the
  // environment, so "white placeholder" and "green image" are exact colours
  // rather than two shades of lit surface.
  const samples = await page.evaluate(async (pngBytes) => {
    const [{ Viewer }, { createSceneDocument }, { buildViewerSceneFromDocument }, { hydrateSceneTextures }] =
      await Promise.all([
        import('/viewer.js' as string),
        import('/scene-document.js' as string),
        import('/scene-document-viewer.js' as string),
        import('/scene-document-textures.js' as string),
      ]);

    const bytes = (values: Float32Array | Uint16Array | Uint8Array) => new Uint8Array(
      values.buffer.slice(values.byteOffset, values.byteOffset + values.byteLength),
    );
    const accessor = (values: Float32Array | Uint16Array | Uint8Array, components: number, componentType: number = 5126) => ({
      bytes: bytes(values), componentType, components, count: values.length / components,
    });

    const document_ = createSceneDocument({
      resources: [{ mimeType: 'image/png', bytes: new Uint8Array(pngBytes), name: 'emissive.png' }],
      textures: [{ resource: 0, sampler: { wrapS: 33071, wrapT: 33071, minFilter: 9728, magFilter: 9728 } }],
      materials: [{
        baseColorFactor: [0, 0, 0, 1],
        metallicFactor: 0,
        roughnessFactor: 1,
        emissiveFactor: [1, 1, 1],
        emissiveTexture: { texture: 0 },
      }],
      accessors: [
        accessor(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3),
        accessor(new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]), 3),
        accessor(new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]), 2),
        accessor(new Uint16Array([0, 1, 2, 0, 2, 3]), 1, 5123),
      ],
      meshes: [{
        primitives: [{
          attributes: { POSITION: 0, NORMAL: 1, TEXCOORD_0: 2 },
          indices: 3,
          material: 0,
        }],
      }],
      nodes: [{ name: 'Quad', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 }],
      rootNodes: [0],
    });

    const canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-100px;top:0;width:64px;height:64px';
    document.body.appendChild(canvas);
    const viewer = new Viewer(canvas);

    const render = (scene: any) => {
      viewer.setScene(scene);
      viewer.showGrid = false;
      viewer.camera.target.set([0, 0, 0]);
      viewer.camera.distance = 3;
      viewer.camera.azimuth = 0;
      viewer.camera.elevation = 0;
      viewer._render();
      const rgba = new Uint8Array(4);
      viewer.gl.readPixels(32, 32, 1, 1, viewer.gl.RGBA, viewer.gl.UNSIGNED_BYTE, rgba);
      return Array.from(rgba);
    };

    const dry = render(buildViewerSceneFromDocument(document_));
    const hydratedScene = await hydrateSceneTextures(buildViewerSceneFromDocument(document_));
    const wet = render(hydratedScene);
    const glError = viewer.gl.getError();
    viewer.dispose();
    canvas.remove();
    return { dry, wet, glError, warnings: hydratedScene.warnings, image: !!hydratedScene.textures[0].image };
  }, Array.from(solidColorPng()));

  expect(samples.glError).toBe(0);
  expect(samples.image).toBe(true);
  expect(samples.warnings).not.toContainEqual(expect.stringContaining('Failed to decode texture'));

  // Unhydrated: the white placeholder emits equally on every channel.
  expect(samples.dry[0]).toBeGreaterThan(200);
  expect(Math.abs(samples.dry[0] - samples.dry[1])).toBeLessThan(8);

  // Hydrated: only the green channel is emitted, so red collapses.
  expect(samples.wet[1]).toBeGreaterThan(200);
  expect(samples.wet[0]).toBeLessThan(samples.wet[1] / 2);
});

test('textures reading one image are hydrated into one bitmap', async ({ page }) => {
  await page.goto('/index.html');
  // A glTF routinely names the same image from many textures — the same map
  // through different sampler settings, or simply the same map on many
  // materials. The document records that as several textures over one resource,
  // and hydration has to preserve it: the viewer keys its GPU uploads on bitmap
  // identity, so a bitmap per texture means an upload per texture. On a real
  // asset (24 textures over one 4096² JPEG) that was ~1.7 GB of texture memory
  // and roughly a second of upload for one image's worth of pixels.
  const observed = await page.evaluate(async (pngBytes) => {
    const [{ createSceneDocument }, { buildViewerSceneFromDocument }, { hydrateSceneTextures }] =
      await Promise.all([
        import('/scene-document.js' as string),
        import('/scene-document-viewer.js' as string),
        import('/scene-document-textures.js' as string),
      ]);

    const sampler = (wrap: number) => ({ wrapS: wrap, wrapT: wrap, minFilter: 9728, magFilter: 9728 });
    const document_ = createSceneDocument({
      resources: [
        { mimeType: 'image/png', bytes: new Uint8Array(pngBytes), name: 'shared.png' },
        { mimeType: 'image/png', bytes: new Uint8Array(pngBytes), name: 'other.png' },
      ],
      // Three textures, two resources: the first two differ only in how they
      // are sampled, which is a GPU parameter and not a reason to decode twice.
      textures: [
        { resource: 0, sampler: sampler(33071) },
        { resource: 0, sampler: sampler(10497) },
        { resource: 1, sampler: sampler(33071) },
      ],
      materials: [{ baseColorFactor: [1, 1, 1, 1], baseColorTexture: { texture: 0 } }],
      accessors: [{
        bytes: new Uint8Array(new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]).buffer),
        componentType: 5126,
        components: 3,
        count: 3,
      }],
      meshes: [{ primitives: [{ attributes: { POSITION: 0 }, material: 0 }] }],
      nodes: [{ name: 'Tri', translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1], mesh: 0 }],
      rootNodes: [0],
    });

    const scene = buildViewerSceneFromDocument(document_);
    // The bytes travel as the document holds them; a copy per texture is the
    // same duplication one step earlier.
    const shareBytes = scene.textures.every((texture: any, index: number) => (
      texture.bytes === document_.resources[document_.textures[index].resource].bytes
    ));
    await hydrateSceneTextures(scene);
    return {
      shareBytes,
      images: scene.textures.map((texture: any) => Boolean(texture.image)),
      distinctImages: new Set(scene.textures.map((texture: any) => texture.image)).size,
      sharedPair: scene.textures[0].image === scene.textures[1].image,
      separatePair: scene.textures[0].image === scene.textures[2].image,
      warnings: scene.warnings,
    };
  }, Array.from(solidColorPng()));

  expect(observed.warnings).not.toContainEqual(expect.stringContaining('Failed to decode texture'));
  expect(observed.images).toEqual([true, true, true]);
  expect(observed.shareBytes).toBe(true);
  // Two resources, so two decodes — not three.
  expect(observed.distinctImages).toBe(2);
  expect(observed.sharedPair).toBe(true);
  expect(observed.separatePair).toBe(false);
});

test('the glTF preview comes from the scene document the export reads', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  // The document is built when the file is opened and drives the summary and
  // every export; before this it was built and then ignored, while the preview
  // opened the same bytes with a second reader. A textured fixture is used
  // because texture bytes only reach the GPU through the hydration step that
  // exists solely for this path — a white frame would mean the switch happened
  // without it.
  await page.locator('#file-input').setInputFiles({
    name: 'emissive.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(emissiveTransformQuad({ offset: 0 })),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('previewing through the direct glTF reader');

  const source = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const scene = state.viewer.scene;
    return {
      document: !!state.currentSceneDocument,
      textures: scene.textures.length,
      // Only the document adapter hands over the source bytes; the direct
      // reader arrives with a decoded image and no bytes at all.
      carriesBytes: scene.textures.every((texture: any) => texture.bytes instanceof Uint8Array),
      hydrated: scene.textures.every((texture: any) => !!texture.image),
    };
  });
  expect(source.document).toBe(true);
  expect(source.textures).toBeGreaterThan(0);
  expect(source.carriesBytes).toBe(true);
  expect(source.hydrated).toBe(true);
});

test('a file the document cannot be built from still previews, and says so', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  await page.locator('#file-input').setInputFiles({
    name: 'emissive.gltf',
    mimeType: 'model/gltf+json',
    buffer: Buffer.from(emissiveTransformQuad({ offset: 0 })),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');

  // Every glTF in testdata survives the document route, so there is no fixture
  // that fails it — that is a measured fact, not an assumption. The branch is
  // therefore driven directly: with no document in hand the preview has to
  // fall back to the reader that used to be the only path, and say why.
  const fallback = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    const { loadPreview } = await import('/app/preview.js' as string);
    state.currentSceneDocument = null;
    await loadPreview('gltf');
    const scene = state.viewer.scene;
    return {
      textures: scene.textures.length,
      // The direct reader decodes during the load and never carries bytes.
      hydrated: scene.textures.every((texture: any) => !!texture.image),
      carriesBytes: scene.textures.some((texture: any) => texture.bytes instanceof Uint8Array),
    };
  });

  await expect(page.locator('#console')).toContainText('previewing through the direct glTF reader');
  await expect(page.locator('#console')).toContainText('Preview ready');
  expect(fallback.textures).toBeGreaterThan(0);
  expect(fallback.hydrated).toBe(true);
  expect(fallback.carriesBytes).toBe(false);
});

test('a KTX2 texture reaches the GPU without being decoded to pixels', async ({ page }) => {
  // What this proves depends on the machine, and it says which: a context that
  // offers a block format has to take the compressed upload, and one that does
  // not has to fall back to pixels rather than to the white placeholder. The
  // failure this guards against is the third outcome, where the texture is
  // read, transcoded, and then quietly never uploaded at all.
  const ktx2 = Array.from(await readFile(path.join(repoRoot, 'testdata', 'ktx2', '2d_etc1s.ktx2')));
  const glb = Array.from(basisTexturedGlb(Uint8Array.from(ktx2)));

  await page.addInitScript(() => {
    window.__textureUploads = { compressed: [], plain: 0 };
    const compressed = WebGL2RenderingContext.prototype.compressedTexImage2D;
    // These monkeypatches capture whatever shape a call happens to arrive in,
    // which is exactly what the DOM lib's overloaded signatures cannot express
    // for a `function` reassigned onto the prototype: cast to `any` at the
    // point of assignment rather than fight the overload set.
    (WebGL2RenderingContext.prototype as any).compressedTexImage2D = function (
      this: WebGL2RenderingContext, ...args: any[]
    ) {
      const [, level, format, width, height, , data] = args;
      window.__textureUploads.compressed.push({ level, format, width, height, bytes: data ? data.byteLength : 0 });
      return (compressed as any).apply(this, args);
    };
    const plain = WebGL2RenderingContext.prototype.texImage2D;
    (WebGL2RenderingContext.prototype as any).texImage2D = function (
      this: WebGL2RenderingContext, ...rest: any[]
    ) {
      // The one-texel white placeholder every texture starts with is not an
      // upload of anything; counting it would hide the case being tested.
      const source = rest[rest.length - 1];
      if (source instanceof ImageBitmap || source instanceof HTMLImageElement) window.__textureUploads.plain++;
      return (plain as any).apply(this, rest);
    };
  });

  await page.goto('/index.html');
  await waitForConverterReady(page);
  await page.locator('#file-input').setInputFiles({
    name: 'basis.glb',
    mimeType: 'model/gltf-binary',
    buffer: Buffer.from(glb),
  });
  await expect(page.locator('#console')).toContainText('Preview ready');
  await expect(page.locator('#console')).not.toContainText('requires a transcoder');
  await expect(page.locator('#console')).not.toContainText('could not be decoded');

  const uploads = await page.evaluate(() => window.__textureUploads);
  const supportsBlockFormat = await page.evaluate(() => {
    const gl = document.createElement('canvas').getContext('webgl2');
    return Boolean(gl && gl.getExtension('WEBGL_compressed_texture_s3tc'));
  });

  if (supportsBlockFormat) {
    // Every level, not just the base: a compressed texture cannot have its
    // mips generated, so an incomplete chain samples as black.
    expect(uploads.compressed.length).toBe(10);
    expect(uploads.compressed[0]).toMatchObject({ level: 0, width: 512, height: 512, bytes: 131072 });
    expect(uploads.compressed.at(-1)).toMatchObject({ level: 9, width: 1, height: 1 });
    console.log(`ktx2 upload: ${uploads.compressed.length} BC1 levels`);
  } else {
    expect(uploads.compressed.length).toBe(0);
    expect(uploads.plain).toBeGreaterThan(0);
    console.log('ktx2 upload: no block format on this context, uploaded as pixels');
  }

  // And it has to be on screen, not merely uploaded. The placeholder is
  // opaque white, so a textured quad filling the viewport cannot be white.
  //
  // Sampled from inside the draw rather than from a screenshot, because the
  // context does not preserve its drawing buffer: anything looking at it
  // between frames sees it already cleared. The viewer only redraws when
  // something marks it dirty, so the frame has to be provoked - resizing the
  // viewport is the least invasive way to ask for one.
  await page.evaluate(() => {
    window.__frameSamples = [];
    window.__frameOriginals = {};
    for (const name of ['drawElements', 'drawElementsInstanced', 'drawArrays', 'drawArraysInstanced']) {
      const original = (WebGL2RenderingContext.prototype as any)[name];
      window.__frameOriginals[name] = original;
      (WebGL2RenderingContext.prototype as any)[name] = function (this: WebGL2RenderingContext, ...args: any[]) {
        const result = original.apply(this, args);
        if (window.__frameSamples.length < 64) {
          const pixel = new Uint8Array(4);
          this.readPixels(
            Math.floor(this.drawingBufferWidth / 2),
            Math.floor(this.drawingBufferHeight / 2),
            1, 1, this.RGBA, this.UNSIGNED_BYTE, pixel,
          );
          window.__frameSamples.push([...pixel]);
        }
        return result;
      };
    }
  });
  await page.setViewportSize({ width: 1180, height: 820 });
  await expect.poll(() => page.evaluate(() => window.__frameSamples.length)).toBeGreaterThan(0);
  const drawn = await page.evaluate(() => {
    for (const [name, original] of Object.entries(window.__frameOriginals)) {
      (WebGL2RenderingContext.prototype as any)[name] = original;
    }
    return window.__frameSamples;
  });

  expect(drawn.some((pixel) => pixel[0] !== 255 || pixel[1] !== 255 || pixel[2] !== 255)).toBe(true);
});

/**
 * A dropped folder, which is the only way to open a model whose companions sit
 * in a sibling directory.
 *
 * Built in the page rather than on disk: `setInputFiles` cannot express a
 * folder — every file arrives with a bare name — and the whole point here is
 * the path. The tree below is the shape that sent us looking, three.js's
 * DamagedHelmet: two models in two folders, the second reaching back through
 * `../` for the buffer the first one owns.
 */
test('a dropped folder offers its models and resolves a sibling directory', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  const observed = await page.evaluate(async () => {
    const positions = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]);
    const encoder = new TextEncoder();
    const gltf = (uri: string) => encoder.encode(JSON.stringify({
      asset: { version: '2.0' },
      scene: 0,
      scenes: [{ nodes: [0] }],
      nodes: [{ mesh: 0 }],
      meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
      buffers: [{ byteLength: 36, uri }],
      bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 36 }],
      accessors: [{
        bufferView: 0, componentType: 5126, count: 3, type: 'VEC3',
        min: [0, 0, 0], max: [1, 1, 0],
      }],
    }));

    // Which files were actually opened. A folder is affordable only because
    // most of it is never read, so this is the assertion that matters most.
    const opened: string[] = [];
    const fileFor = (name: string, bytes: Uint8Array) => {
      const file = new File([bytes as BlobPart], name);
      const original = file.arrayBuffer.bind(file);
      Object.defineProperty(file, 'arrayBuffer', {
        value: () => { opened.push(name); return original(); },
      });
      return file;
    };

    const tree = {
      'glTF': {
        'Helmet.gltf': fileFor('Helmet.gltf', gltf('Helmet.bin')),
        'Helmet.bin': fileFor('Helmet.bin', new Uint8Array(positions.buffer)),
        'unused.bin': fileFor('unused.bin', new Uint8Array(36)),
      },
      'glTF-instancing': {
        'HelmetInstanced.gltf': fileFor('HelmetInstanced.gltf', gltf('../glTF/Helmet.bin')),
      },
      'README.md': fileFor('README.md', encoder.encode('# not a model')),
    };

    // The smallest stand-in for a FileSystemEntry the walker accepts.
    const entryFor = (name: string, node: any): any => (node instanceof File ? {
      isFile: true, isDirectory: false, name,
      file: (onSuccess: any) => onSuccess(node),
    } : {
      isFile: false, isDirectory: true, name,
      createReader() {
        let done = false;
        return {
          readEntries(onSuccess: any) {
            if (done) return onSuccess([]);
            done = true;
            onSuccess(Object.entries(node).map(([key, value]) => entryFor(key, value)));
          },
        };
      },
    });

    const root = entryFor('Helmet', tree);
    const event = new Event('drop', { bubbles: true, cancelable: true });
    Object.defineProperty(event, 'dataTransfer', {
      value: { items: [{ webkitGetAsEntry: () => root }], files: [] },
    });
    document.getElementById('drop-zone')!.dispatchEvent(event);

    const { state } = await import('/app/state.js' as string);
    for (let attempt = 0; attempt < 100 && !state.currentSourceData; attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    const picker = document.getElementById('file-model-picker')!;

    // The field takes the whole bar — the name's left edge to the remove
    // button's right — and the list is the width of the field, which is what
    // the control has always done. Squeezed into a column beside the name it
    // was less than half that, and every row came back cut to an ellipsis.
    const triggerButton = document.getElementById('file-model-trigger')!;
    triggerButton.click();
    await new Promise((resolve) => setTimeout(resolve, 50));
    const menu = document.getElementById('file-model-menu');
    const box = (element: Element | null) => element!.getBoundingClientRect();
    const layout = {
      sameWidth: Math.round(box(menu).width) === Math.round(box(triggerButton).width),
      spansBar: box(triggerButton).left <= box(document.getElementById('file-name')).left + 1
        && box(triggerButton).right >= box(document.getElementById('clear-file')).right - 1,
    };
    triggerButton.click();

    const chosen = () => ({
      path: state.currentModelPath,
      resources: Object.keys(state.currentSourceResources),
    });
    const first = chosen();

    // And the other model out of the same drop, without asking for it again.
    const select = document.getElementById('file-model') as HTMLSelectElement;
    select.value = 'Helmet/glTF-instancing/HelmetInstanced.gltf';
    select.dispatchEvent(new Event('change', { bubbles: true }));
    for (let attempt = 0; attempt < 100
      && state.currentModelPath !== 'Helmet/glTF-instancing/HelmetInstanced.gltf'; attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    return {
      first,
      layout,
      second: chosen(),
      offered: [...select.options].map((option) => [option.value, option.textContent]),
      pickerShown: !(picker as HTMLElement).hidden,
      opened,
      selected: state.currentSelection.length,
      // A path is longer than the panel it sits in, and the label is nowrap, so
      // the control has to truncate rather than push the panel wider.
      fits: picker.getBoundingClientRect().right
        <= document.getElementById('file-info')!.getBoundingClientRect().right + 1,
    };
  });

  // Both models are offered, labelled by what differs rather than by the folder
  // they share, and the shorter path is the one that opened.
  expect(observed.pickerShown).toBe(true);
  expect(observed.fits).toBe(true);
  expect(observed.layout.spansBar).toBe(true);
  expect(observed.layout.sameWidth).toBe(true);
  expect(observed.offered).toEqual([
    ['Helmet/glTF/Helmet.gltf', 'glTF/Helmet.gltf'],
    ['Helmet/glTF-instancing/HelmetInstanced.gltf', 'glTF-instancing/HelmetInstanced.gltf'],
  ]);
  expect(observed.first.path).toBe('Helmet/glTF/Helmet.gltf');
  expect(observed.first.resources).toEqual(['Helmet.bin']);

  // The case a file picker cannot supply at all: the buffer is a directory up
  // and back down, and it is keyed by the URI the document wrote.
  expect(observed.second.path).toBe('Helmet/glTF-instancing/HelmetInstanced.gltf');
  expect(observed.second.resources).toEqual(['../glTF/Helmet.bin']);

  // Five files in the folder; `unused.bin` and `README.md` were never read, and
  // `Helmet.bin` was read once per model that named it.
  expect(observed.selected).toBe(5);
  expect(observed.opened).toEqual([
    'Helmet.gltf', 'Helmet.bin', 'HelmetInstanced.gltf', 'Helmet.bin',
  ]);

  await expect(page.locator('#console')).not.toContainText('External resource denied');
});

/**
 * The same folder, chosen with the button rather than dropped.
 *
 * Dragging is not available to everyone — a keyboard user cannot drop at all —
 * so the folder route needs a control. `webkitdirectory` makes an input
 * folder-only, hence a second one beside the file picker rather than a mode on
 * the first. It fills `webkitRelativePath`, so what arrives is the same list of
 * paths a drop produces and takes the same route from there.
 */
test('a folder chosen with the button opens the same way a dropped one does', async ({ page }) => {
  await page.goto('/index.html');
  await waitForConverterReady(page);

  // Alternatives of the same weight, so they are the same size, and neither
  // may break its caption across two lines. Side by side in a sidebar this
  // narrow, the longer caption wrapped and left the pair ragged; stacked, both
  // take the column's width and the question does not arise. Checked at
  // several widths because the defect only appeared at one of them.
  const buttons = await page.evaluate(() => {
    const sidebar = document.querySelector('.sidebar') as HTMLElement;
    const original = sidebar.style.width;
    const measured: Array<{
      width: string; count: number; widths: number[]; wrapped: boolean; overflows: boolean;
    }> = [];
    for (const width of ['360px', '300px', '260px', '220px', '190px']) {
      sidebar.style.width = width;
      const labels = [...document.querySelectorAll('.browse-row label')];
      const zone = document.getElementById('drop-zone')!.getBoundingClientRect();
      measured.push({
        width,
        count: labels.length,
        widths: labels.map((label) => Math.round(label.getBoundingClientRect().width)),
        wrapped: labels.some((label) => label.scrollWidth > label.clientWidth + 1),
        overflows: labels.some((label) => label.getBoundingClientRect().right > zone.right + 1),
      });
    }
    sidebar.style.width = original;
    return measured;
  });
  for (const measured of buttons) {
    expect(measured.count, `at ${measured.width}`).toBe(2);
    expect(measured.widths[0], `at ${measured.width}`).toBe(measured.widths[1]);
    expect(measured.wrapped, `at ${measured.width}`).toBe(false);
    expect(measured.overflows, `at ${measured.width}`).toBe(false);
  }

  const folder = path.join(repoRoot, 'testdata', 'Fox');
  await page.locator('#folder-input').setInputFiles(folder);

  await expect(page.locator('#console')).toContainText('Preview ready');
  // Fox/glTF/Fox.gltf names Fox.bin and Texture.png beside it — the selection
  // a file picker would have needed three separate clicks to assemble.
  await expect(page.locator('#console')).not.toContainText('External resource denied');
  await expect(page.locator('#console')).not.toContainText('not in the selection');

  const observed = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    return {
      path: state.currentModelPath,
      resources: Object.keys(state.currentSourceResources).sort(),
      selected: state.currentSelection.length,
      pickerShown: !(document.getElementById('file-model-picker') as HTMLElement).hidden,
    };
  });

  expect(observed.path).toBe('Fox/glTF/Fox.gltf');
  expect(observed.resources).toEqual(['Fox.bin', 'Texture.png']);
  // One model in the folder, so nothing to choose between and no picker.
  expect(observed.pickerShown).toBe(false);
  expect(observed.selected).toBeGreaterThan(observed.resources.length);
});

test('converter parses files in a background Web Worker rather than on the main thread', async ({ page }) => {
  await page.addInitScript(() => {
    const spawned: string[] = [];
    const NativeWorker = window.Worker;
    (window as unknown as { __spawnedWorkers: string[] }).__spawnedWorkers = spawned;
    window.Worker = new Proxy(NativeWorker, {
      construct(target, args, newTarget) {
        spawned.push(String(args[0]));
        return Reflect.construct(target, args, newTarget);
      },
    });
  });

  await page.goto('/index.html');
  await waitForConverterReady(page);

  const workerScriptRequests: string[] = [];
  page.on('request', (request) => {
    const url = new URL(request.url());
    if (url.pathname.endsWith('.js')) {
      workerScriptRequests.push(`${url.pathname}${url.search}`);
    }
  });

  const drcBytes = await readFile(path.join(repoRoot, 'testdata', 'car.drc'));
  await page.locator('#file-input').setInputFiles({
    name: 'car.drc',
    mimeType: 'application/octet-stream',
    buffer: drcBytes,
  });

  await expect(page.locator('#console')).toContainText('Successfully parsed car.drc');
  await expect(page.locator('#console')).toContainText('Preview ready');

  const workerUrls = await page.evaluate(
    () => (window as unknown as { __spawnedWorkers: string[] }).__spawnedWorkers,
  );
  expect(workerUrls.some((url) => url.includes('parse-worker.js?v='))).toBe(true);
  // Every JS request triggered by the worker must be versioned: because module
  // workers ignore the page's import map, parse-worker.js must be bundled with
  // no unversioned relative imports like parse-tasks.js.
  expect(workerScriptRequests.some((url) => url.startsWith('/app/parse-worker.js?v='))).toBe(true);
  expect(workerScriptRequests.filter((url) => !url.includes('?v='))).toEqual([]);

  // Source bytes transferred to the worker must be transferred back so export
  // and state inspection still hold the full file.
  const sourceLength = await page.evaluate(async () => {
    const { state } = await import('/app/state.js' as string);
    return state.currentSourceData?.byteLength ?? 0;
  });
  expect(sourceLength).toBe(drcBytes.length);
});
