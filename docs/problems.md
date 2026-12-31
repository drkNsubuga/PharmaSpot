# When something goes wrong

Your data is saved after every step. Restarting PharmaSpot never loses a completed sale.

| Message or problem | What to do |
|---|---|
| **Barcode … is not in your products** | Choose **Add this product**. The open sale waits for you. |
| **… cannot be sold. It has expired** | Take it off the shelf. If the box shows a later date, receive it as a [delivery](deliveries.md) with the right batch. |
| **Not enough left. This product is blocked** | The owner chose this for controlled medicines. [Count the shelf](stock.md#count-a-shelf). |
| **You already have …** | The product exists. For a new batch, receive a [delivery](deliveries.md). |
| **This barcode belongs to …** | Two products cannot share a barcode. Check that you scanned the right box. |
| **Two products would both be …** | Nothing was saved. Untick one of them, or add the brand to its name. See [Strength](products.md#strength). |
| **… still needs a strength** | Type it from the box, or untick that line. |
| **Somebody changed … in the meantime** | Nothing was saved. Open the page again to see how the product is now. |
| **… is not a month and year** | Type the expiry date like 06/2028. |
| **Too many wrong tries. Wait … min** | Wait, then type the right PIN. Did you forget it? See [I forgot the PIN](owner.md#i-forgot-the-pin). |
| **There is still stock of …** | A product can only be taken off when nothing is left. [Count it](stock.md#count-a-shelf) as 0, or throw the rest away. |
| **… is in a sale on hold, or in a delivery that waits** | Finish that sale or delivery first. Then you can stop selling the product. |
| **… is no longer sold** | The owner can [bring it back](products.md#stop-selling-a-product). |
| **The copy could not be made** | The disk may be full. Make space, then try again under **More**, **Backups**. |
| **This file is damaged or is not a PharmaSpot backup** | Choose another copy. Your shop has not changed. |
| **This shop was opened with a newer PharmaSpot** | Update PharmaSpot on this computer. |
| **… a batch is recalled, and not enough is left of the good ones** | Sell less, or another medicine. Do not take the recalled batch. See [Recall a batch](recall.md). |
| **… is recalled. Do not accept it** | Give the boxes back to the supplier. |
| **The browser did not open** | Type the address on the screen into your browser yourself. |
| **PharmaSpot cannot open your shop** | Restart the computer. If it stays, send us the line on the screen. |
| **… has no price yet** | The owner sets a price: open the product under **Stock** and choose **Edit**. |
| **This is not a complete PharmaSpot 1.x backup** | Make a new backup in 1.x with **File**, then **Backup**. Do not unzip it. |
| **This shop already has products or sales** | [Moving from 1.x](from-version-1.md) works only into a new, empty shop. |
| **PharmaSpot 2 did not exist on this date** | The date of the computer is wrong. [Correct it](#the-date-on-this-computer-is-wrong). |
| **This rate is not possible** | Type the [VAT rate](vat.md) as a number, such as 7.5 for 7.5%. |
| **The smallest amount cannot change any more** | Sales or stock are already recorded. Set up a new shop if the currency was wrong from the start. |

## The date on this computer is wrong

PharmaSpot blocks expired medicine by the date of your computer. Old computers sometimes forget it, so PharmaSpot compares it with the last time you used it.

![A warning above the products says that the date of the computer is wrong](images/wrong-date.png)

1. Open the date and time settings of the computer.
2. Correct the date, the time and the time zone.
3. Come back to PharmaSpot. The warning leaves by itself.

Until then you can go on selling. PharmaSpot counts on from the last day it was open, so expired medicine stays blocked and the [cash-up](cash-up.md) stays right.

Is the date wrong again every morning? Then the small battery inside the computer is empty. A technician can replace it.

**Is this date right?** PharmaSpot asks this when nobody used it for more than 45 days. Look at the date. If it is right, choose **Yes, the date is right**.

**The date is right, but the warning stays.** Then PharmaSpot was used before with a wrong, later date. The owner chooses **Correct the date**, then **The date is right**.

## A picture cannot be opened

PharmaSpot opens JPEG, PNG and WebP pictures. Photos from some iPhones are HEIC: send them to the computer as JPEG.

## The scanner does nothing

1. Test it in another program, such as Notepad. A number should appear.
2. The scanner must send **Enter** after the number. Most do. Otherwise, its own booklet shows how to switch that on.
3. Open **Stock** and scan the box. If PharmaSpot does not know the barcode, [add it to the product](products.md#several-barcodes).

## The receipt does not print

PharmaSpot uses the printer of your computer. Print a test page from Windows, macOS or Linux first. In the print window, choose your receipt printer and its paper width.

## PharmaSpot does not open a second time

PharmaSpot opens only once on a computer, so there is never a second open sale. When you start it again, the window that is already open comes to the front, with your sale in it. To serve another customer, choose **Hold sale**.

## Get help

Open **More**, then **Help and about**. There you can ask a question or report a mistake. See [Help and new versions](help.md).
