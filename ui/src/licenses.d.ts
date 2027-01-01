/** Made by scripts/licenses.mjs while the page is built. */
declare module "virtual:licenses" {
  export interface UsedPackage {
    name: string;
    version: string | null;
    /** As an SPDX expression. */
    license: string;
    url: string;
    /** Their places in `texts`. */
    texts: number[];
  }
  const licenses: { packages: UsedPackage[]; texts: string[] };
  export default licenses;
}
