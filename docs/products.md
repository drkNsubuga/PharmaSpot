# Products

Open **Stock**, then **Add a product**. Anyone may add a product. **Changing** one needs the owner's PIN, because prices are part of it.

![Adding a product, with a preview of its shelf label](images/product.png)

| Field | What to type |
|---|---|
| **Medicine name** | The name of the medicine itself, such as Ciprofloxacin. |
| **Strength** | As on the box: 500 mg, 1%, 125 mg/5 ml. |
| **Brand** | Optional, such as Ciproxin. Staff can search for it too. |
| **Form** | Tablets and capsules can be sold in strips. |
| **Barcode** | Scan the box. Leave it empty if there is none. See [Several barcodes](#several-barcodes). |
| **Shelf** | Where it stands, such as B3. PharmaSpot shows it with every sale. |
| **Warn me below** | You get a warning when less than this is left. |

When staff add a product, the owner sees it under [Reports](reports.md) and as **New** above the list in **Stock**. Look at the price and choose **The price is right**, or correct it with **Edit**.

## Prices for tablet, strip and box

Type a price for every pack you sell. A strip may cost less than ten single tablets; PharmaSpot shows the price per tablet so you can compare.

Leave the strip or box price empty if you do not sell it that way.

In a shop with [VAT](vat.md), the owner also chooses **With VAT** or **Exempt** here. The price is always what the customer pays.

## Several barcodes

A box and a strip often have different barcodes. Or two makers put different ones on the same medicine.

1. Open **Stock**, choose the product, then **Edit**.
2. Scan the next barcode. It goes to the list, wherever the cursor is. Without a scanner, choose **More barcodes, or another pack** and type it.
3. Beside each barcode, choose what a scan sells: a tablet, a strip or a box. If you choose nothing, it is one strip, or one piece when there are no strips.
4. Choose **Save product**, and type the owner's PIN.

![Two barcodes: one sells a strip, the other a box](images/barcodes.png)

**Remove** takes a barcode away. A barcode can belong to only one product. If another product has it, PharmaSpot says which one.

Zeros in front are kept. It does not matter whether your scanner sends them.

## Many products at once

Open **More**, then **Shelves and strengths**, and type the owner's PIN. This helps most after [moving from 1.x](from-version-1.md).

### Shelf

1. Choose **Shelf**. **No shelf** shows only the products that still need one.
2. Tick the products that stand together. Your ticks stay while you search for the next ones.
3. Type their shelf, and choose **Save**.

### Strength

PharmaSpot looks for products whose strength still stands in the name, such as “Paracetamol 500mg”.

![The old name beside the new name and strength](images/strengths.png)

1. Choose **Strength**. On the left is the name as it is now. Beside it are the new name and the strength that PharmaSpot found.
2. Compare the line **with the box**. If it is right, tick it. If not, correct it first. Leave out what you do not know.
3. Choose **Save**. The next lines move up.

> [!WARNING]
> **A wrong strength can harm a patient.** PharmaSpot reads only the name, and does not know the medicine. Tick only what you compared with the box.

Under **Not sure** are the names where PharmaSpot does not guess, such as “Vitamin C 1000”. Type the strength from the box. Things such as soap need none: leave them.

Would two products become the same? Then PharmaSpot warns you and does not save. Add the brand to one of the names, or [stop selling](#stop-selling-a-product) one of them.

Everything you ticked is saved, or nothing is. Old receipts keep the old name. You find each change under [History](history.md#changes).

## Pictures

A picture is optional. It helps with creams, syrups and cosmetics, and helps new staff to find the right box. You see it on the **Sold most here** tiles and in the details under **Stock**.

Choose a file, drop it on the box, or paste it. PharmaSpot makes it small by itself, and every backup includes it.

> [!WARNING]
> **Always read the name and the strength.** Many boxes look alike, and makers change them. Use a photo of your own box, and replace it when the box changes. Do not use a picture from the internet: it may show another strength.

## When the count says zero

- **Warn, then sell.** Best for most products. If it is on the shelf, you can sell it, and it is marked for a recount.
- **Block the sale.** For controlled medicines, where every tablet must be accounted for.

## Change a price

1. Open **Stock** and choose the product.
2. Choose **Edit**.
3. Change the price, choose **Save product**, and type the owner's PIN.

Old receipts keep their old price.

## Stop selling a product

1. Open **Stock** and choose the product. There must be nothing left: [count it](stock.md#count-a-shelf) as 0, or throw the rest away.
2. Choose **Stop selling…**, then **Stop selling**, and type the owner's PIN.

It disappears from **Sell** and **Stock**. Old receipts and reports keep it. To bring it back, choose **No longer sold** above the list, then **Sell it again**. Afterwards, scan its barcode under **Edit**.

> [!NOTE]
> The same medicine with a new expiry date is **not** a new product. Receive it as a [delivery](deliveries.md) with its own batch.
