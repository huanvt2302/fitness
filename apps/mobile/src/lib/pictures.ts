import type { UserCard } from './ipc';

/** Served by Rust inside the app only. Every request is checked again. */
const BASE = 'http://media.localhost';

export const draftPicture = (draftId: string) => `${BASE}/draft/${draftId}`;
export const postPicture = (postId: string, mediaId: string) => `${BASE}/post/${postId}/${mediaId}`;
export const workoutPicture = (photoId: string) => `${BASE}/workout/${photoId}`;
export const avatarPicture = ({ id, avatarVersion }: Pick<UserCard, 'id' | 'avatarVersion'>) =>
  avatarVersion && `${BASE}/avatar/${id}/${avatarVersion}`;
