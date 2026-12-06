// Checks the MCP resources of chemifree-mcp (P82 S3) with the SDK's client, on the same chemifree-api that
// scripts/mcp-client-check.mjs uses for the tools. The client must see the resources capability with neither
// subscribe nor listChanged, and list the three resources and the one template, each with a description. Each
// resource is read and compared with the API's own reply: the operation catalog, the document list (the fields of
// each document, not its autosave draft), one document's snapshot with its unsaved edit, and the command schema,
// which must equal the golden file. A URI that names no resource, or a document id that breaks the server's rule,
// is refused before any request is built, and a document that the server does not hold is refused by the server.
// Every refusal is -32002, because the SDK negotiates protocol 2025-11-25 and rmcp keeps that code.
// scripts/mcp-client-check.mjs calls checkResources.

import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const SCHEMA_PATH = fileURLToPath(
  new URL('../crates/application/tests/data/command-schema/commands.schema.json', import.meta.url),
)
const CAPABILITIES_URI = 'chemifree://capabilities'
const DOCUMENTS_URI = 'chemifree://documents'
const COMMAND_SCHEMA_URI = 'chemifree://schema/commands'
const SNAPSHOT_PREFIX = 'chemifree://documents/'
// The SDK negotiates 2025-11-25, so rmcp keeps resource-not-found as -32002. A peer that negotiated 2026-07-28 gets
// -32602 for the same refusal, which this check does not negotiate.
const RESOURCE_NOT_FOUND = -32002
// The text that the snapshot operation gives for a document the server does not hold; the read's error ends with it.
const UNKNOWN_DOCUMENT_TEXT = 'document.snapshot: outcome error, revision n/a'
const LISTED_RESOURCES = [
  [CAPABILITIES_URI, 'capabilities', 'application/json'],
  [DOCUMENTS_URI, 'documents', 'application/json'],
  [COMMAND_SCHEMA_URI, 'command_schema', 'application/json'],
]
const LISTED_TEMPLATES = [['chemifree://documents/{document_id}', 'document_snapshot', 'application/json']]

/**
 * The entry fields that a read must reproduce. `recovery` and `saved_at_ms` are left out: an autosave draft can
 * change them.
 */
function listedFields({ id, title, revision, atom_count, bond_count, open, unsaved_changes }) {
  return { id, title, revision, atom_count, bond_count, open, unsaved_changes }
}

/** The text of the one content item that a read of `uri` returns. The item must carry `uri` and the JSON media type. */
async function readText(client, uri) {
  const { contents } = await client.readResource({ uri })
  assert.equal(contents.length, 1, `${uri} has one content item`)
  const [content] = contents
  assert.equal(content.uri, uri)
  assert.equal(content.mimeType, 'application/json')
  assert.equal(typeof content.text, 'string')
  return content.text
}

/** Every listed resource and template has a description, which a client shows to its user. */
function assertDescribed(entries) {
  for (const { name, description } of entries) {
    assert.equal(typeof description, 'string', `${name} has a description`)
    assert.notEqual(description, '', `${name} has a non-empty description`)
  }
}

/**
 * URIs that the server refuses before any request is built: a path segment, a query, a fragment, percent-encoding,
 * an id that breaks the rule, a scheme or case that differs, and a URI that names nothing. Each refusal's data is
 * the URI.
 */
function refusedUris(documentId) {
  return [
    `${SNAPSHOT_PREFIX}${documentId}/atoms`,
    `${SNAPSHOT_PREFIX}${documentId}?include=atoms`,
    `${SNAPSHOT_PREFIX}${documentId}#atoms`,
    `${SNAPSHOT_PREFIX}%41`,
    `${SNAPSHOT_PREFIX}No-Such-Document`,
    SNAPSHOT_PREFIX,
    'CHEMIFREE://capabilities',
    'chemifree://unknown',
  ]
}

/**
 * Checks the resources of the server that `client` is connected to. `expected` holds the API's own replies for the same
 * server state: `documentId`, `catalog` (capabilities.inspect), `documents` (GET /api/v1/documents) and `snapshot`
 * (document.snapshot of `documentId`). `state.step` names each part before it runs. Throws at the first failed check.
 */
export async function checkResources(state, client, expected) {
  state.step = 'resources capability'
  assert.deepEqual(client.getServerCapabilities()?.resources, {})

  state.step = 'resources/list'
  const { resources } = await client.listResources()
  assert.deepEqual(
    resources.map((resource) => [resource.uri, resource.name, resource.mimeType]),
    LISTED_RESOURCES,
  )
  assertDescribed(resources)

  state.step = 'resources/templates/list'
  const { resourceTemplates } = await client.listResourceTemplates()
  assert.deepEqual(
    resourceTemplates.map((template) => [template.uriTemplate, template.name, template.mimeType]),
    LISTED_TEMPLATES,
  )
  assertDescribed(resourceTemplates)

  state.step = `read ${CAPABILITIES_URI}`
  const catalog = JSON.parse(await readText(client, CAPABILITIES_URI))
  assert.equal(catalog.operation, 'capabilities.inspect')
  assert.equal(catalog.outcome, 'ok')
  assert.deepEqual(catalog.result, expected.catalog.result)

  state.step = `read ${DOCUMENTS_URI}`
  const listing = JSON.parse(await readText(client, DOCUMENTS_URI))
  assert.deepEqual(listing.truncated, expected.documents.truncated)
  assert.deepEqual(listing.unreadable, expected.documents.unreadable)
  assert.deepEqual(listing.documents.map(listedFields), expected.documents.documents.map(listedFields))
  assert.deepEqual(listing.documents.map((document) => document.id), [expected.documentId])

  const snapshotUri = `${SNAPSHOT_PREFIX}${expected.documentId}`
  state.step = `read ${snapshotUri}`
  const snapshot = JSON.parse(await readText(client, snapshotUri))
  assert.equal(snapshot.operation, 'document.snapshot')
  assert.equal(snapshot.outcome, 'ok')
  assert.equal(snapshot.document_revision, expected.snapshot.document_revision)
  assert.deepEqual(snapshot.result.document, expected.snapshot.result.document)
  // Nothing was saved, so this atom is in the read only because the running server holds the unsaved edit.
  assert.equal(snapshot.result.document.atoms.length, 1)

  state.step = `read ${COMMAND_SCHEMA_URI}`
  assert.equal(await readText(client, COMMAND_SCHEMA_URI), readFileSync(SCHEMA_PATH, 'utf8'))

  state.step = `resource refusal ${SNAPSHOT_PREFIX}no-such-document`
  await assert.rejects(client.readResource({ uri: `${SNAPSHOT_PREFIX}no-such-document` }), (error) => {
    assert.equal(error.code, RESOURCE_NOT_FOUND)
    assert.ok(error.message.endsWith(UNKNOWN_DOCUMENT_TEXT), error.message)
    return true
  })

  for (const uri of refusedUris(expected.documentId)) {
    state.step = `resource refusal ${uri}`
    await assert.rejects(client.readResource({ uri }), (error) => {
      assert.equal(error.code, RESOURCE_NOT_FOUND)
      assert.deepEqual(error.data, { uri })
      return true
    })
  }
}
