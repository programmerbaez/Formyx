import brandLogo from '../../src-tauri/icons/128x128.png';

/** The original square artwork is bundled locally, never fetched remotely. */
export function BrandLogo({ size = 32 }: { size?: number }) {
  return <img className="logo" src={brandLogo} width={size} height={size} style={{ width: size, height: size }} alt="" aria-hidden="true" />;
}
