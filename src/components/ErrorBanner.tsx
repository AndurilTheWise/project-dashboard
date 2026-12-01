import "./error-banner.css";

interface ErrorBannerProps {
  message: string;
}

export function ErrorBanner({ message }: ErrorBannerProps) {
  return (
    <div className="error-banner" role="alert">
      <span className="error-banner__mark" aria-hidden="true" />
      <span>{message}</span>
    </div>
  );
}
