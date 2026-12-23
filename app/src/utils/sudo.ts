import { isBackendError } from '../api';

/** The supplied prompt validates/stores the password. Retry the action once. */
export async function retryWithSudo<T>(action: () => Promise<T>, request: (wrong: boolean) => Promise<void>): Promise<T> {
  try { return await action(); }
  catch (e) {
    if (!isBackendError(e) || !['sudo_password_required', 'sudo_wrong_password'].includes(e.code)) throw e;
    await request(e.code === 'sudo_wrong_password');
    return action();
  }
}
