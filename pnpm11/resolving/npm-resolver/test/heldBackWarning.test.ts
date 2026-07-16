import { afterEach, beforeEach, expect, test } from '@jest/globals'
import { streamParser } from '@pnpm/logger'
import { createFetchFromRegistry } from '@pnpm/network.fetch'
import { createNpmResolver } from '@pnpm/resolving.npm-resolver'
import { fixtures } from '@pnpm/test-fixtures'
import type { Registries } from '@pnpm/types'
import { loadJsonFileSync } from 'load-json-file'
import { temporaryDirectory } from 'tempy'

import { getMockAgent, setupMockAgent, teardownMockAgent } from './utils/index.js'

const f = fixtures(import.meta.dirname)
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const isPositiveMeta = loadJsonFileSync<any>(f.find('is-positive-full.json'))
const registries: Registries = { default: 'https://registry.npmjs.org/' }
const fetch = createFetchFromRegistry({})
const getAuthHeader = () => undefined
const createResolveFromNpm = createNpmResolver.bind(null, fetch, getAuthHeader)

afterEach(async () => {
  await teardownMockAgent()
})

beforeEach(async () => {
  await setupMockAgent()
})

test('does not warn when minimumReleaseAge alone holds back an update', async () => {
  getMockAgent().get(registries.default.replace(/\/$/, ''))
    .intercept({ path: '/is-positive', method: 'GET' })
    .reply(200, isPositiveMeta)

  const { resolveFromNpm } = createResolveFromNpm({
    cacheDir: temporaryDirectory(),
    fullMetadata: true,
    registries,
    storeDir: temporaryDirectory(),
  })
  const { result, warnings } = await captureWarnings(() => resolveFromNpm({
    alias: 'is-positive',
    bareSpecifier: '^3.0.0',
  }, {
    preferredVersions: {
      'is-positive': { '3.0.0': 'version' },
    },
    publishedBy: new Date('2015-08-17T19:26:00.508Z'),
    updateRequested: true,
  }))

  expect(result!.id).toBe('is-positive@3.0.0')
  expect(warnings).not.toContainEqual(expect.stringContaining('was updated to 3.0.0, not 3.1.0'))
})

test('warns when a preferred version genuinely holds back an update', async () => {
  getMockAgent().get(registries.default.replace(/\/$/, ''))
    .intercept({ path: '/is-positive', method: 'GET' })
    .reply(200, isPositiveMeta)

  const { resolveFromNpm } = createResolveFromNpm({
    cacheDir: temporaryDirectory(),
    fullMetadata: true,
    registries,
    storeDir: temporaryDirectory(),
  })
  const { result, warnings } = await captureWarnings(() => resolveFromNpm({
    alias: 'is-positive',
    bareSpecifier: '>=3.0.0 <4.0.0',
  }, {
    preferredVersions: {
      'is-positive': { '3.0.0': 'version' },
    },
    updateRequested: true,
  }))

  expect(result!.id).toBe('is-positive@3.0.0')
  expect(warnings).toContainEqual(expect.stringContaining('was updated to 3.0.0, not 3.1.0'))
})

test('keeps the preference warning when missing publish times disable the age filter', async () => {
  const { time: _time, ...metaWithoutTime } = isPositiveMeta
  getMockAgent().get(registries.default.replace(/\/$/, ''))
    .intercept({ path: '/is-positive', method: 'GET' })
    .reply(200, metaWithoutTime)

  const { resolveFromNpm } = createResolveFromNpm({
    cacheDir: temporaryDirectory(),
    fullMetadata: true,
    ignoreMissingTimeField: true,
    registries,
    storeDir: temporaryDirectory(),
  })
  const { result, warnings } = await captureWarnings(() => resolveFromNpm({
    alias: 'is-positive',
    bareSpecifier: '^3.0.0',
  }, {
    preferredVersions: {
      'is-positive': { '3.0.0': 'version' },
    },
    publishedBy: new Date('2015-08-17T19:26:00.508Z'),
    updateRequested: true,
  }))

  expect(result!.id).toBe('is-positive@3.0.0')
  expect(warnings).toContainEqual(expect.stringContaining('was updated to 3.0.0, not 3.1.0'))
})

async function captureWarnings<Result> (
  action: () => Promise<Result>
): Promise<{ result: Result, warnings: string[] }> {
  const warnings: string[] = []
  const reporter = (log: { level?: string, message?: string }) => {
    if (log.level === 'warn' && log.message != null) warnings.push(log.message)
  }
  streamParser.on('data', reporter as never)
  try {
    return { result: await action(), warnings }
  } finally {
    streamParser.removeListener('data', reporter as never)
  }
}
