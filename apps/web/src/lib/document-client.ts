import { DocumentClient } from '@/lib/document-contract'

/**
 * The page's client for the local document API. The editor and the scene layout share it: one client
 * holds one session and one service generation, so a restart that either of them observes is the restart
 * the other keys on. A second client would keep its own session, and a layout could be asked of a process
 * other than the one the drawing on screen came from. use-preferences.ts deliberately keeps its own client, because
 * preferences are not tied to the editor's session.
 */
export const documentClient = new DocumentClient()
