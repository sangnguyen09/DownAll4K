const brandLogoUrl = new URL("../../assets/branding/downall4k-app-icon.svg", import.meta.url).href;

export function BrandLogo() {
  return <img className="brand-logo" src={brandLogoUrl} width="40" height="40" alt="" aria-hidden="true" draggable={false} />;
}
