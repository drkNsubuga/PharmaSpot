# Spreadsheets

Bring many products in at once from Excel or another spreadsheet program. Or take your data out: it belongs to you. Both are under **More**, then **Spreadsheets**, and need the owner's PIN.

## Bring products in

1. Choose **Get an empty template** and save it. It has the right columns, and a second page with examples. You can also use a list that you already have.
2. Fill it in and save it as an Excel workbook (.xlsx). A .csv file with commas or semicolons works too; choose “CSV UTF-8” when you save it.
3. Choose **Choose a file**.
4. **What is in each column?** PharmaSpot asks this when it does not know a column. Choose what it holds, or **Do not use**. Then choose **Look at the products**.
5. Look at what would come in. **Nothing is saved yet.**
6. Choose **Bring in … products**.

![What would come in, what stays out, and why](images/spreadsheets.png)

All of these products come in, or none. PharmaSpot makes a [copy of your shop](backups.md) just before. Was it the wrong file? Restore that copy.

**Compare the first products with your file before you go on:** the prices, the amounts, and the expiry dates.

### Products that are already there

A product with the same name, strength, form and brand stays exactly as it is, with its price and its stock. So you can choose the same file again: nothing comes in twice. To change a price, [edit the product](products.md#change-a-price). To add stock, receive a [delivery](deliveries.md).

### Rows that stay out

PharmaSpot shows the row and the reason, and brings in the others. Correct these rows in your file and choose it again.

### The columns

Only the name and the price of a single unit are needed.

| Column | What to type |
|---|---|
| **Medicine name**, **Strength**, **Form**, **Brand**, **Shelf** | As under [Products](products.md). The form is Tablet, Capsule, Syrup, Cream, Injection, Inhaler, Sachet or Other. |
| **Warn below (single units)** | You get a warning when fewer than this are left. Count tablets here, not strips. |
| **Barcode** | Several with a semicolon between them. Does one of them sell a box? Type the pack behind it: 6009000000011; 6009000000028 (Box). |
| **Single unit** | The smallest thing you sell, such as Tablet or Bottle. Empty: the usual one for the form. |
| **Price of a single unit** | The price of one tablet or one bottle. |
| **Units in a strip**, **Price of a strip** | Leave the price empty if you do not sell strips. |
| **Units in a box**, **Price of a box** | The same for boxes. |
| **Amount in stock** | What is on the shelf now. |
| **Counted in** | Tablet, Strip or Box. Empty: single units. |
| **Batch**, **Expiry date** | From the box. Type the date like 05/2028. When there is a day, it comes before the month: 31/05/2028. |
| **Cost of one** | What you paid for one of what you counted: one strip, when you counted strips. |
| **VAT** | Only for shops that are registered for [VAT](vat.md): **With VAT** or **Exempt**, or yes and no. Empty: exempt. |

Do you have two batches of one medicine? Use two rows with the same name, strength, form and brand. In the second row, only the batch columns are needed.

> [!IMPORTANT]
> Excel changes what you type. It cuts the zeros in front of a barcode, and makes a date of this year out of 05/28. In our template these columns are text, so this does not happen. In your own file, format the columns with strengths, barcodes, batches and expiry dates as **Text** before you type.

A file can have 10,000 rows and 10 MB. For more, use several files.

## Take your data out

Each button makes an Excel file. Choose where to save it.

- **Products and prices.** This file can also be brought into another shop.
- **Stock by batch.** Every batch with its expiry date, how much is left, what it cost, and whether it is good, expired or recalled.
- **Sales and refunds.** Choose **This month**, **Last month** or **Choose days**. There is one row for each medicine on a receipt. What came back is a row of its own with an amount below zero, so the sums are right. For shops with [VAT](vat.md), each row has its rate, and the VAT that is inside what was paid.

Barcodes and batch numbers stay as they are, with their zeros.

> [!WARNING]
> These files show your prices, costs and sales to everybody who has them. They are not a backup either: keep your [backups](backups.md) too.
