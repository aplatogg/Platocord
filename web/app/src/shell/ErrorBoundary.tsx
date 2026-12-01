import { Component, type ErrorInfo, type ReactNode, useEffect } from 'react';
import { isRouteErrorResponse, useRouteError } from 'react-router';

function errorMessage(error: unknown): string {
  if (isRouteErrorResponse(error)) {
    return error.statusText || `HTTP ${error.status}`;
  }
  if (error instanceof Error) {
    return error.message || error.name;
  }
  if (typeof error === 'string' && error.trim()) {
    return error;
  }
  return 'An unexpected rendering error occurred.';
}

function ErrorFallbackView({ error }: { error: unknown }) {
  return (
    <div className="flex min-h-screen w-full items-center justify-center bg-[var(--pageBG)] p-6 text-[var(--labelPrimary)]">
      <div className="w-full max-w-md rounded-2xl border border-white/10 bg-[var(--glassMaterialBackground)] p-6 shadow-xl backdrop-blur-xl">
        <h1 className="type-[700_20px/26px] text-[var(--labelPrimary)]">Something went wrong</h1>
        <p className="mt-2 break-words type-[400_14px/20px] text-[var(--labelSecondary)]">{errorMessage(error)}</p>
        <div className="mt-5 flex flex-wrap gap-3">
          <button
            type="button"
            className="rounded-pill bg-[var(--keyColor)] px-4 py-2 type-[600_14px/18px] text-white transition-opacity hover:opacity-90"
            onClick={() => window.location.reload()}
          >
            Reload Platocord
          </button>
          <button
            type="button"
            className="rounded-pill border border-white/15 px-4 py-2 type-[600_14px/18px] text-[var(--labelPrimary)] transition-colors hover:bg-white/10"
            onClick={() => window.location.assign('/home')}
          >
            Go Home
          </button>
        </div>
      </div>
    </div>
  );
}

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  error: unknown;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  override state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: unknown): ErrorBoundaryState {
    return { error };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error('Platocord UI error:', error, info.componentStack);
  }

  override render() {
    if (this.state.error !== null) {
      return <ErrorFallbackView error={this.state.error} />;
    }
    return this.props.children;
  }
}

export function RouteErrorFallback() {
  const error = useRouteError();
  useEffect(() => {
    console.error('Platocord route error:', error);
  }, [error]);
  return <ErrorFallbackView error={error} />;
}
