type ErrorReporter = (message: string) => void;

let report: ErrorReporter = message => console.error(message);

export const setErrorReporter = (reporter: ErrorReporter): void => { report = reporter; };

export const errorMessage = (error: unknown): string => {
  if (error instanceof Error) return error.message;
  return typeof error === 'string' && error ? error : 'A művelet nem sikerült.';
};

export function runAction(action: Promise<unknown>): void {
  action.catch((error: unknown) => report(errorMessage(error)));
}
